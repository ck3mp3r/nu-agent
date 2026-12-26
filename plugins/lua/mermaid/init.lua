-- A mermaid plugin: `render_mermaid` renders the diagram source into a
-- character-cell card, and `render_mermaid_preview` draws that card for the
-- terminal before the host asks permission. The call writes nothing.
--
-- The Lua twin of the `mod.nu` of `plugins/nu/mermaid/`: every family the manifest
-- declares draws here, and a block the plugin does not know — or one its own family
-- rejects — draws the verbatim fallback card: an unknown dialect is never silently
-- empty.

plugin_manifest({
    name = "mermaid",
    version = "0.1.0",
    capabilities = {},
    tools = {
        {
            name = "render_mermaid",
            description = [==[Render the mermaid diagram source into a character-cell card the terminal draws; the call writes nothing. A leading YAML frontmatter block — an open `---` line, any body, a closing `---` line — is accepted and ignored; a `---` without its closing `---` is not frontmatter. Flowchart: `graph` or `flowchart` with direction TB (or TD), BT, LR, RL; node text square `a[text]`, round `a(text)` or curly `a{text}`, stadium `a([text])`, subroutine `a[[text]]` or cylinder `a[(text)]`, hexagon `a{{text}}`, parallelogram `a[/text/]` or `a[\text\]`, trapezoid `a[/text\]` or `a[\text/]`, asymmetric `a>text]`; edges `A --> B`, `A --- B`, `A -.-> B`, chains `A --> B --> C`, node lists `A & B --> C & D` (every listed node joins every other), labelled `A -->|text| B`, `A -- text --> B`, `A -. text .-> B`, `A -.->|text| B`; an edge whose separator carries no `>` (`A --- B`) draws no head at its target — the run's own line reaches the wall — and `A <-- B` draws the head at the source alone; arrowheads at both ends `A <--> B`; circle or cross end glyphs `A o--o B`, `A x--x B`, `A o-->o B`, `A x-->x B`, `A o-->x B`, `A --o B`, `A --x B`; each of them also with pipe labels: `A <-->|text| B`, `A o--o|text| B`, `A x--x|text| B`, `A o-->o|text| B`, `A x-->x|text| B`, `A o-->x|text| B`, `A --o|text| B`, `A --x|text| B`; dotted end glyphs `A <-.-> B`, `A o-.o B`, `A x-.x B`, `A o-.-> B`, `A x-.-> B`, with pipe labels `A <-.->|text| B`, `A o-.o|text| B`, `A x-.x|text| B`, `A o-.->|text| B`, `A x-.->|text| B`; thick links `A ==> B` and the headless `A === B`, labelled thick `A == text ==> B` and `A ==>|text| B`; `subgraph id [title]` closed by `end`, nested to any depth, `direction` inside honored; `style` and `classDef` lines accepted and ignored; `%%` comment lines are accepted (a `%%` line is a comment; a `%%` inside a label is text). State: `stateDiagram` or `stateDiagram-v2` top to bottom, `[*]` as the start and final pseudo-states, transitions `A --> B` and `A --> B: label`, aliases `state <id> as <alias>`, quoted-first aliases `state "<text>" as <id>` (the quoted text shows in place of the id), and description lines `<id>: <text>` (the alias or description shows in place of the id), composite `state id { ... }`, fork and join annotations `state <id> <<fork>>` and `state <id> <<join>>` drawn as a one-row bar, notes `note left of <id>: <text>` and `note right of <id>: <text>` drawn as a note row under their state's box. Sequence: `sequenceDiagram` or `sequence`, `participant x` and `participant x as alias`, `actor x` and `actor x as alias`, messages `A->B: text`, `A-->B: text`, `A->>B: text`, `A-->>B: text`, `autonumber`, notes `note over A, B: text`, `note left of A: text` and `note right of A: text`; frames `alt` with `else` branches, `opt`, `loop`, `par` with `and` branches, `break`, and `rect` (its colour argument ignored), nested to any depth, closed by `end`; activation suffixes `A->>+B: text` (activates the target) and `A->>-B: text` (deactivates the sender), standalone activation statements `activate <id>` (opens the bar) and `deactivate <id>` (closes it), participant lifecycle `create <id>` and `destroy <id>`, the keyword forms `create participant <id>`, `create actor <id>` (the actor keyword draws the face), `destroy participant <id>` and `destroy actor <id>`; a created lane needs no message (`create <id>` renders the lane and its box); `%%` comment lines are accepted (a `%%` line is a comment; a `%%` inside a label is text); an activation whose matching deactivation never lands rejects the block. Pie: `pie` or `pie title <text>` with `<label>: <number>` rows; `showData` rejects. Swimlanes: `swimlane` with the flowchart's optional direction, over the flowchart body (`subgraph id [title]` lanes closed by `end`, nodes and edges), drawn exactly as the flowchart's containers are. Usecase: `usecase` with the flowchart's optional direction, over flowchart nodes, `actor <id>` or `actor <id> as <text>`, `systemBoundary <id>` or `systemBoundary <id>[<title>]` containers closed by `end`, and flowchart edges. Architecture: `architecture-beta` or `architecture`, with `group <id>[(<icon>)][<label>]`, `service <id>[(<icon>)][<label>]` and `junction <id>` declarations whose `in <group>` names the container they draw in, and side-lettered edges `<a>:<X> -- <Y>:<b>` whose letters drop and whose `<` and `>` heads map to the flowchart's `---`, `-->`, `<--` and `<-->` forms; an icon drops and only the label draws. Agentflow: `agentflow` or `agentflow-beta` with the flowchart's optional direction, over flowchart nodes and edges, `flow <id>` or `flow <id>[<title>]` containers closed by `end`, `@{ shape: <alias> }` node tails — `task`, `tool`, `input`, `decision`, `refdoc` and `action` map to the engine's round, subroutine, leaning, curly, stadium and hexagon boxes — and the `-.-` headless dotted edge. Block: `block` or `block-beta` with a `columns <n>` line (required before the first block; `columns auto` rejects), blocks `a` or `a[label]` with an optional `:<n>` span, `space` cells, `block:<id>[:<span>]` composites closed by `end`, flowchart edges between boxes that share a row or a column drawn as a straight run and between boxes that share neither drawn as a one-bend elbow that leaves the source box centre and heads into the target box centre, and `style`/`classDef` lines accepted and ignored. Class: `classDiagram` or `classDiagram-v2` with `class <id>["<label>"]` boxes, a `{ ... }` body whose lines become member rows and `Foo : member` lines, relations `<|--`, `--|>`, `*--`, `--*`, `o--`, `--o`, `-->`, `<--`, `..>`, `<..`, `--` and `..` drawn with their end glyphs, cardinalities folded into the edge label as `<left> · <right>`, and `note for <id> "text"` and floating `note "text"` rows, `namespace <name> { ... }` containers holding the classes, edges and notes inside them, and `~T~` generic text on titles and members drawn as written. ER: `erDiagram` with entity boxes and their `{ <type> <name> ... }` attribute rows as written, relations `<entity> <end>--<end> <entity> : <label>` whose ends are `||`, `|o`, `}o` and `}|` (and their mirrored right-side spellings) drawn with the bar, circle and crow's-foot glyphs, and `..` for a dotted relation. Requirement: `requirementDiagram` with `requirement`, `functionalRequirement`, `interfaceRequirement`, `performanceRequirement`, `physicalRequirement`, `designConstraint` and `element` boxes whose `{ ... }` field lines draw as written, each box titled with its kind and carrying its name as the first row, and `<a> - <rel> -> <b>` relations with `contains`, `copies`, `derives`, `satisfies`, `verifies`, `refines` or `traces`. C4: `C4Context`, `C4Container`, `C4Component`, `C4Dynamic` or `C4Deployment` with `Person`, `System`, `SystemDb`, `SystemQueue`, `Container`, `ContainerDb` and `ContainerQueue` boxes (and their `_Ext` forms) whose rows carry the label, a `Container`'s tech and the description, `System_Boundary(alias, <label>) { ... }`, `Enterprise_Boundary(alias, <label>) { ... }` and `Container_Boundary(alias, <label>) { ... }` containers, and `Rel(a, b, <label>)` edges — `BiRel` with an arrow at both ends, and the directed `Rel_R`, `Rel_L`, `Rel_B` and `Rel_D` forms with the side they name. Mindmap: `mindmap` with an indentation tree — the first line the root, each later line one level deeper where indented deeper, a sibling at the same indent, closing nesting where indented less — whose nodes are bare text, quoted text, `id["Label"]` or round `(text)`, a `::icon(...)` suffix dropped, drawn with the root top-centre and its children alternating left and right on one rail a side. Gitgraph: `gitGraph` or `gitgraph` with `commit` (optional `id:`, `tag:`, `type:` and `order:` attributes — `type` and `order` accepted and ignored), `branch <name>`, `checkout <name>` and `merge <name>` (optional `id:`), drawn as a row per branch and a column per commit or merge, the id above the dot and the tag below. Timeline: `timeline` with period lines `<period> : <event> : <event>` — the text before the first `:` the period, the rest its events split on `:` and trimmed, a line without `:` a period with no events — drawn as a column per period in declaration order, its period in a header box over one plain text row per event, each band as wide as its longest line; `title <text>` and `section <text>` accept and draw nothing, and a colour statement rejects. TreeView: `treeView` or `treeView-beta` read from either input mode — indentation (tabs expanded to spaces first), or box-drawing connectors `├──`, `└──`, `┣━━` and `┗━━` whose connector column is the depth — drawn as one row per node, the root bare and every other row prefixed by `│ ` for each ancestor that has a later sibling and then `├─ ` or `└─ `, a trailing `/` and a quoted label drawn as written; the suffixes `:::class` and `icon(name)` accept and draw nothing, `## text` draws on its own row under the label, and a node that jumps more than one level rejects. Kanban: `kanban` with an indentation body — depth-1 lines name the columns and deeper lines the cards of the column before them, a line's `@{ ... }` suffix accepted and drawn as nothing, a quoted text and `id["Label"]` drawn as its label — drawn as one box per column side by side in declaration order, the column name the title row and one row per card under it. Any other source, or any unsupported line inside an accepted family, fails the call with a three-line error: `cannot render: <first statement>`, then `line <N>: <statement>` and `why: <reason>`.]==],
            preview = "render_mermaid_preview",
            redraw = true,
            parameters = {
                type = "object",
                properties = {
                    content = {
                        type = "string",
                        description = "The mermaid diagram source.",
                    },
                },
                required = { "content" },
            },
        },
    },
})

-- ─── the plugin's modules ───────────────────────────────────────────────────

local core = require("core")
local endpoints = require("endpoints")
local edge_mod = require("edge")
local dialects = require("dialects")
local parse_mod = require("parse")
local draw_mod = require("draw")
local draw_box = require("draw-box")
local rows_tb = require("rows-tb")
local ladder = require("ladder")

local block = require("block")
local class = require("class")
local er = require("er")
local requirement = require("requirement")
local c4 = require("c4")
local pie = require("pie")
local sequence = require("sequence")
local mindmap = require("mindmap")
local gitgraph = require("gitgraph")
local timeline = require("timeline")
local treeview = require("treeview")
local kanban = require("kanban")

-- ─── families ───────────────────────────────────────────────────────────────

-- The renderer each family draws with, keyed by the first token of a block's
-- first statement. Every family the manifest declares names one here; a family
-- the table does not name draws the verbatim fallback card in the preview and is
-- the tool's to reject.
local FAMILIES = {
    ["graph"] = ladder.render_flowchart,
    ["flowchart"] = ladder.render_flowchart,
    ["swimlane"] = ladder.render_flowchart,
    ["usecase"] = ladder.render_flowchart,
    ["architecture"] = ladder.render_flowchart,
    ["architecture-beta"] = ladder.render_flowchart,
    ["agentflow"] = ladder.render_flowchart,
    ["agentflow-beta"] = ladder.render_flowchart,
    ["block"] = block.render_block,
    ["block-beta"] = block.render_block,
    ["stateDiagram"] = ladder.render_flowchart,
    ["stateDiagram-v2"] = ladder.render_flowchart,
    ["classDiagram"] = class.render_class,
    ["classDiagram-v2"] = class.render_class,
    ["erDiagram"] = er.render_er,
    ["requirementDiagram"] = requirement.render_requirement,
    ["C4Context"] = c4.render_c4,
    ["C4Container"] = c4.render_c4,
    ["C4Component"] = c4.render_c4,
    ["C4Dynamic"] = c4.render_c4,
    ["C4Deployment"] = c4.render_c4,
    ["mindmap"] = mindmap.render_mindmap,
    ["gitGraph"] = gitgraph.render_gitgraph,
    ["gitgraph"] = gitgraph.render_gitgraph,
    ["timeline"] = timeline.render_timeline,
    ["treeView"] = treeview.render_treeview,
    ["treeView-beta"] = treeview.render_treeview,
    ["kanban"] = kanban.render_kanban,
    ["sequenceDiagram"] = sequence.render_sequence,
    ["sequence"] = sequence.render_sequence,
    ["pie"] = pie.render_pie,
}

-- The card for `content` at `width`. The first statement's first token names the
-- family; a family the plugin does not know draws the source as it arrived, as
-- does a block whose own renderer answers the fallback.
local function render(content, width)
    local draw_width = core.normalize_width(width)
    local statements = core.family_statements(content)
    local family = ""
    if #statements > 0 then
        family = core.first_word(statements[1].statement)
    end
    local draw = FAMILIES[family] or core.fallback_card
    return draw(content, draw_width)
end

-- ─── tools ──────────────────────────────────────────────────────────────────

-- The parse each declared family runs at the tool boundary: a block a family
-- rejects fails the call, so the model reads the reason instead of a preview it
-- cannot see through.
local PARSERS = {
    ["graph"] = parse_mod.parse_flowchart,
    ["flowchart"] = parse_mod.parse_flowchart,
    ["swimlane"] = parse_mod.parse_flowchart,
    ["usecase"] = parse_mod.parse_flowchart,
    ["architecture"] = parse_mod.parse_flowchart,
    ["architecture-beta"] = parse_mod.parse_flowchart,
    ["agentflow"] = parse_mod.parse_flowchart,
    ["agentflow-beta"] = parse_mod.parse_flowchart,
    ["block"] = block.parse_block,
    ["block-beta"] = block.parse_block,
    ["stateDiagram"] = parse_mod.parse_flowchart,
    ["stateDiagram-v2"] = parse_mod.parse_flowchart,
    ["classDiagram"] = class.parse_class,
    ["classDiagram-v2"] = class.parse_class,
    ["erDiagram"] = er.parse_er,
    ["requirementDiagram"] = requirement.parse_requirement,
    ["C4Context"] = c4.parse_c4,
    ["C4Container"] = c4.parse_c4,
    ["C4Component"] = c4.parse_c4,
    ["C4Dynamic"] = c4.parse_c4,
    ["C4Deployment"] = c4.parse_c4,
    ["mindmap"] = mindmap.parse_mindmap,
    ["gitGraph"] = gitgraph.parse_gitgraph,
    ["gitgraph"] = gitgraph.parse_gitgraph,
    ["timeline"] = timeline.parse_timeline,
    ["treeView"] = treeview.parse_treeview,
    ["treeView-beta"] = treeview.parse_treeview,
    ["kanban"] = kanban.parse_kanban,
    ["sequenceDiagram"] = sequence.parse_sequence,
    ["sequence"] = sequence.parse_sequence,
    ["pie"] = pie.parse_pie,
}

-- The declared tool: the source is the whole argument. The family's parse throws
-- with the offending statement's line and the reason; this boundary catches that
-- throw and fails the call with the block's first statement above them, so the
-- model reads the rejection; a drawable block answers the fixed record. The call
-- has no side effect; the card is the preview's contract.
function render_mermaid(content)
    local statements = core.family_statements(content)
    local header = ""
    if #statements > 0 then
        header = statements[1].statement
    end
    local ok, failure = pcall(function()
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local first = statements[1]
        local family = core.first_word(first.statement)
        if FAMILIES[family] == nil then
            error(string.format("  line %d: %s\n  why: unknown family", first.line, header), 0)
        end
        local parse = PARSERS[family]
        if parse ~= nil then
            parse(content)
        end
    end)
    if not ok then
        error("cannot render: " .. header .. "\n" .. tostring(failure), 0)
    end
    return { result = "rendered" }
end

-- The pre-gate card: the render at the terminal's width.
function render_mermaid_preview(content)
    return render(content, core.read_width())
end
