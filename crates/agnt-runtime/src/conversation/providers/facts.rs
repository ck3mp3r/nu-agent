//! The facts a turn's wire is bound to: the catalog spec, priced by the ladder.

use rig::catalog::{Catalog, ModelFacts, ModelSpec as RigModelSpec, ReasoningSupport};
use rig::providers::registry::ProviderId;

use crate::config::models_cache::{
    Modalities as CacheModalities, ModelCost, ModelSpec as CacheModelSpec,
};
use crate::config::pricing::{PricingView, ResolvedPricing};
use crate::config::resolver::{LEVEL_OFF, parse_effort};

/// A completion wire that takes the facts it encodes and prices with.
///
/// rig declares `with_facts` per wire type rather than on a trait, so this
/// names the three wires the cached clients build. It exists only to let
/// [`bind_and_erase`] stay generic over the wire.
pub(super) trait BindFacts {
    fn bind_facts(self, facts: ModelFacts) -> Self;
}

impl BindFacts for rig::providers::openai::wire::OpenAiWire {
    fn bind_facts(self, facts: ModelFacts) -> Self {
        self.with_facts(facts)
    }
}

impl BindFacts for rig::providers::anthropic::wire::Messages {
    fn bind_facts(self, facts: ModelFacts) -> Self {
        self.with_facts(facts)
    }
}

impl BindFacts for rig::providers::openai::wire::Chat {
    fn bind_facts(self, facts: ModelFacts) -> Self {
        self.with_facts(facts)
    }
}

/// Bind the model's resolved facts to its wire, then erase it.
///
/// The vendor is the wire's own `describe().name`, so the wire owns the name
/// its facts are filed under. A parallel per-provider table could drift from
/// the wire and make `ModelFacts::for_model`'s bound-path check miss silently.
///
/// Answers the erased model and that same name: the vendor a consumer files the
/// model's spec under is the one the wire reported, not one it derived.
pub(super) fn bind_and_erase<W, T>(
    model: rig::Model<W, T>,
    model_name: &str,
    cache_section: &str,
    pricing: Option<&PricingView<'_>>,
    config_pricing: Option<&ModelCost>,
) -> (rig::DynModel<rig::operation::Completion>, Option<String>)
where
    W: rig::wire::Wire<Op = rig::operation::Completion> + BindFacts,
    T: rig::driver::Transport<W>,
{
    // Owned so the wire borrow ends before the facts are bound to it.
    let vendor = model.wire.describe().name.to_string();
    let mut model = model;
    if let Some(facts) = model_facts(&vendor, model_name, cache_section, pricing, config_pricing) {
        model.wire = model.wire.bind_facts(facts);
    }
    (model.erase(), Some(vendor))
}

/// The facts the wire encodes and prices with: the model's catalog spec
/// with the ladder's prices laid on it.
///
/// The spec is filed under `vendor`, the name the wire reports, because rig
/// answers a wire's `spec()` only for a spec filed under that vendor.
///
/// `None` when there is no ladder to consult and no configured price, so the
/// wire keeps the built-in catalog's answer rather than losing the prices rig
/// already knows.
fn model_facts(
    vendor: &str,
    model_name: &str,
    cache_section: &str,
    pricing: Option<&PricingView<'_>>,
    config_pricing: Option<&ModelCost>,
) -> Option<ModelFacts> {
    if pricing.is_none() && config_pricing.is_none() {
        return None;
    }
    let id = ProviderId::catalog(vendor)?;
    let cache_spec = pricing.and_then(|view| view.cache_spec(cache_section, model_name));
    let mut spec = base_spec(id, model_name, cache_spec);
    spec.pricing = match pricing {
        Some(view) => view.pricing_for(cache_section, model_name, config_pricing),
        None => ResolvedPricing::from_config(config_pricing),
    }
    .pricing;
    Some(ModelFacts::new(spec))
}

/// The spec the wire is bound to: rig's built-in row when it lists the model,
/// else a minimal spec built from the cache row.
pub(super) fn base_spec(
    id: ProviderId,
    model_name: &str,
    cache_spec: Option<&CacheModelSpec>,
) -> RigModelSpec {
    if let Some(resolved) = Catalog::builtin().get(id, model_name) {
        return resolved.spec.clone();
    }
    let mut spec = RigModelSpec::new(id, model_name);
    let Some(cache_spec) = cache_spec else {
        return spec;
    };
    spec = spec
        .with_display_name(&cache_spec.name)
        .with_context_window(cache_spec.limit.context)
        .with_max_output_tokens(cache_spec.limit.output)
        .with_tools(cache_spec.tool_call)
        .with_reasoning(reasoning_support(cache_spec));
    if let Some(input) = cache_spec.limit.input {
        spec = spec.with_max_input_tokens(input);
    }
    if let Some(modalities) = &cache_spec.modalities {
        modalities.apply_modalities(&mut spec);
    }
    spec
}

/// The cache row's input modalities, copied onto the spec a wire reads.
///
/// A local trait on the cache row rather than an inherent impl in `config`: the
/// row is data, and rig's spec is the wire vocabulary, so the module that knows
/// both carries the copy.
trait ApplyModalities {
    /// Copy the row's input modalities onto the spec, so a wire that filters
    /// images reads the same answer the cache lists.
    fn apply_modalities(&self, spec: &mut RigModelSpec);
}

impl ApplyModalities for CacheModalities {
    fn apply_modalities(&self, spec: &mut RigModelSpec) {
        let reads = |name: &str| self.input.iter().any(|listed| listed == name);
        spec.input.text = reads("text");
        spec.input.image = reads("image");
        spec.input.audio = reads("audio");
        spec.input.video = reads("video");
        spec.input.pdf = reads("pdf");
    }
}

/// rig's view of the reasoning the cache row lists.
///
/// The row's `reasoning_options` words are the wire words rig encodes: a level
/// word becomes a listed effort, and `none` makes the model one that can turn
/// its reasoning off. A row that lists no reasoning at all says nothing about
/// the model, so it maps to [`ReasoningSupport::Unknown`], which refuses
/// nothing — rig's own default, "does not reason", would refuse every typed
/// effort on a model the cache files but does not describe.
fn reasoning_support(cache_spec: &CacheModelSpec) -> ReasoningSupport {
    let mut levels = Vec::new();
    let mut can_disable = false;
    for word in &cache_spec.reasoning_options {
        if word == LEVEL_OFF {
            can_disable = true;
        } else if let Some(effort) = parse_effort(word) {
            levels.push(effort);
        }
    }
    if levels.is_empty() && !can_disable {
        return ReasoningSupport::Unknown { default: None };
    }
    ReasoningSupport::Listed {
        levels,
        budget: None,
        can_disable,
        default: None,
    }
}
