pub(crate) mod content;
pub(crate) mod format;
pub(crate) mod git;
pub(crate) mod help;

pub(crate) use content::*;
pub(crate) use git::*;

#[cfg(test)]
#[path = "../../../test/runtime/status/test.rs"]
pub(crate) mod test;

#[cfg(test)]
#[path = "../../../test/runtime/status/format.rs"]
pub(crate) mod format_test;

#[cfg(test)]
#[path = "../../../test/runtime/status/cost.rs"]
pub(crate) mod cost_test;

#[cfg(test)]
#[path = "../../../test/runtime/status/help.rs"]
pub(crate) mod help_test;

#[cfg(test)]
#[path = "../../../test/runtime/status/availability.rs"]
pub(crate) mod availability_test;
