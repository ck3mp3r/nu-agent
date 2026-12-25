-- A mermaid plugin: `render_mermaid` renders the diagram source into a
-- character-cell card, and `render_mermaid_preview` draws that card for the
-- terminal before the host asks permission. The call writes nothing.
--
-- The Lua twin of the `mod.nu` beside it: every family the manifest declares
-- draws here, and a block the plugin does not know — or one its own family
-- rejects — draws the verbatim fallback card: an unknown dialect is never
-- silently empty.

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

-- ─── core ───────────────────────────────────────────────────────────────────

-- A width the host has not published reads as the default: the bridge answers 0
-- until a surface publishes one, and a renderer must never divide a card by it.
local function normalize_width(width)
    if width <= 0 then
        return 80
    end
    return width
end

-- The viewport width the card is drawn into. The one bridge call in this script:
-- everything below takes the width as a parameter, so a test can drive it.
local function read_width()
    return normalize_width(ui.width())
end

-- The text without the whitespace at either end: the six characters the Nushell
-- `str trim` drops.
local function trim(text)
    return (text:gsub("^%s+", ""):gsub("%s+$", ""))
end

-- The text without the whitespace at its end.
local function trim_right(text)
    return (text:gsub("%s+$", ""))
end

-- The source's lines, one per row. An empty source has no line at all, and a
-- trailing newline does not open one; each line loses its own closing carriage
-- return.
local function lines_of(text)
    local lines = {}
    if text == "" then
        return lines
    end
    local start = 1
    while true do
        local index = text:find("\n", start, true)
        if index == nil then
            lines[#lines + 1] = text:sub(start)
            break
        end
        local line = text:sub(start, index - 1)
        if line:sub(-1) == "\r" then
            line = line:sub(1, -2)
        end
        lines[#lines + 1] = line
        start = index + 1
    end
    if text:sub(-1) == "\n" then
        table.remove(lines)
    end
    return lines
end

-- `text` split on every `separator`: an empty part is a part too, so `a;;b`
-- answers three parts, the middle one empty.
local function split_row(text, separator)
    local parts = {}
    local start = 1
    while true do
        local index = text:find(separator, start, true)
        if index == nil then
            parts[#parts + 1] = text:sub(start)
            break
        end
        parts[#parts + 1] = text:sub(start, index - 1)
        start = index + #separator
    end
    return parts
end

-- A statement's first token: the text up to the first space, which is what names
-- the block's family.
local function first_word(statement)
    return statement:match("^[^ ]*")
end

-- Whether a list holds `value`.
local function holds(list, value)
    for _, one in ipairs(list) do
        if one == value then
            return true
        end
    end
    return false
end

-- A record's fields, copied: a reader that would write to a record it was handed
-- writes to a copy instead, so a node stays what the block declared it.
local function copy_of(record)
    local out = {}
    for key, value in pairs(record) do
        out[key] = value
    end
    return out
end

-- The largest number of a list: a layout only asks where the list is not empty.
local function largest(numbers)
    local top = numbers[1]
    for index = 2, #numbers do
        if numbers[index] > top then
            top = numbers[index]
        end
    end
    return top
end

-- The cells a Nushell range `from..<to` walks. A range that runs upward answers the
-- cells between them and an empty one answers none, but a start past the end walks
-- back down — `2..<1` is the one-cell range `[2]` there — so a layout that writes a
-- cell per step writes that cell too.
local function nu_range(from, to)
    local out = {}
    if from == to then
        return out
    end
    local step = 1
    if from > to then
        step = -1
    end
    for value = from, to - step, step do
        out[#out + 1] = value
    end
    return out
end

-- One list's items followed by another's.
local function joined(list, other)
    local out = {}
    for _, one in ipairs(list) do
        out[#out + 1] = one
    end
    for _, one in ipairs(other) do
        out[#out + 1] = one
    end
    return out
end

-- ─── graphemes ──────────────────────────────────────────────────────────────

-- A codepoint that rides the cluster before it: a combining mark, a variation
-- selector, an emoji skin-tone modifier, or the zero width joiner.
local function joins_previous(code)
    return (code >= 0x0300 and code <= 0x036F)
        or (code >= 0x1AB0 and code <= 0x1AFF)
        or (code >= 0x1DC0 and code <= 0x1DFF)
        or (code >= 0x20D0 and code <= 0x20FF)
        or (code >= 0xFE00 and code <= 0xFE2F)
        or (code >= 0x1F3FB and code <= 0x1F3FF)
        or (code >= 0xE0100 and code <= 0xE01EF)
        or code == 0x200D
end

-- A regional indicator: the two halves of a flag pair up, so a second one rides
-- the first.
local function is_regional(code)
    return code >= 0x1F1E6 and code <= 0x1F1FF
end

-- The text's clusters. A card counts cells in clusters, so a family emoji joined
-- by zero width joiners is one cell and the card never draws half a character.
local function clusters(text)
    local cells = {}
    if utf8.len(text) == nil then
        for index = 1, #text do
            cells[#cells + 1] = text:sub(index, index)
        end
        return cells
    end
    local start_byte = nil
    local join_next = false
    local lone_regional = false
    for position, code in utf8.codes(text) do
        local absorbs = start_byte ~= nil
            and (join_next or joins_previous(code) or (lone_regional and is_regional(code)))
        if absorbs then
            join_next = code == 0x200D
            lone_regional = false
        else
            if start_byte ~= nil then
                cells[#cells + 1] = text:sub(start_byte, position - 1)
            end
            start_byte = position
            join_next = code == 0x200D
            lone_regional = is_regional(code)
        end
    end
    if start_byte ~= nil then
        cells[#cells + 1] = text:sub(start_byte)
    end
    return cells
end

-- The cells the text occupies.
local function cell_length(text)
    return #clusters(text)
end

-- The cells `first` through `last`, both ends included.
local function cell_slice(text, first, last)
    return table.concat(clusters(text), "", first, last)
end

-- ─── render core ────────────────────────────────────────────────────────────

-- The verbatim fallback: say the source was not rendered, then print it as it
-- arrived, one row per line. An unknown dialect is never silently empty. The
-- width goes unused, and the parameter stays: it is every renderer's signature.
local function fallback_card(content, width)
    local card = { "mermaid: unrendered — source follows" }
    for _, line in ipairs(lines_of(content)) do
        card[#card + 1] = line
    end
    return table.concat(card, "\n")
end

-- The source without a leading YAML frontmatter block: an open `---` line, any
-- body, and the `---` line that closes it are dropped, so the block reads from
-- the statement after them. An open line with no closing line is not frontmatter:
-- the source comes back unchanged and the open line reads as an ordinary
-- statement.
local function strip_frontmatter(content)
    local lines = lines_of(content)
    if #lines == 0 or trim(lines[1]) ~= "---" then
        return content
    end
    local close = nil
    for index = 2, #lines do
        if trim(lines[index]) == "---" then
            close = index
            break
        end
    end
    if close == nil then
        return content
    end
    local body = {}
    for index = close + 1, #lines do
        body[#body + 1] = lines[index]
    end
    return table.concat(body, "\n")
end

-- A label cut to a budget of cells, the last cell of it being `…`. The budget is
-- the cells the label may occupy, and the cut is never empty: with two cells or
-- more one label character survives beside the `…`, so a narrow card still names
-- the box it drew; with one cell the `…` stands alone, which still says text was
-- dropped.
local function label_cut(label, budget)
    if cell_length(label) <= budget then
        return label
    end
    if budget <= 1 then
        return "…"
    end
    return cell_slice(label, 1, budget - 1) .. "…"
end

-- The statements a block's family is read from: one per line, each line split on
-- `;`, trimmed, the empty ones and the `%%` comment lines dropped. Each statement
-- carries the 1-based physical source line it was written on, so a header reject
-- names the line the header sits on and not the top of the block. A leading
-- frontmatter block is dropped first, and the lines it took still count.
local function family_statements(content)
    local body = strip_frontmatter(content)
    local dropped = #lines_of(content) - #lines_of(body)
    local statements = {}
    for index, line in ipairs(lines_of(body)) do
        local statement = trim(line)
        if statement ~= "" and statement:sub(1, 2) ~= "%%" then
            for _, part in ipairs(split_row(statement, ";")) do
                local trimmed = trim(part)
                if trimmed ~= "" then
                    statements[#statements + 1] = {
                        line = index + dropped,
                        statement = trimmed,
                    }
                end
            end
        end
    end
    return statements
end

-- ─── endpoints ────────────────────────────────────────────────────────────

-- The bracket forms a node id may carry: the opening and the closing text, the
-- glyph the content may not pass, and the shape the pair draws. The list runs
-- longest-first, the way the reader tries them: a `[[..]]` before a `[..]`, a
-- `[(..)]` before a `[..]`, and a slanted `[` form before the plain square
-- bracket it starts with.
local ENDPOINT_FORMS = {
    { open = "{{", close = "}}", barred = "}", shape = "hexagon" },
    { open = "[[", close = "]]", barred = "]", shape = "subroutine" },
    { open = "[(", close = ")]", barred = ")", shape = "cylinder" },
    { open = "([", close = "])", barred = "]", shape = "stadium" },
    { open = "[/", close = "/]", barred = "]", shape = "parallelogram-r" },
    { open = "[\\", close = "\\]", barred = "]", shape = "parallelogram-l" },
    { open = "[/", close = "\\]", barred = "]", shape = "trapezoid-l" },
    { open = "[\\", close = "/]", barred = "]", shape = "trapezoid-r" },
    { open = ">", close = "]", barred = "]", shape = "asym" },
    { open = "[", close = "]", barred = "]", shape = "square" },
    { open = "(", close = ")", barred = ")", shape = "round" },
    { open = "{", close = "}", barred = "}", shape = "curly" },
}

-- The bracket a node id carries, read from the text just past the id: the label
-- and shape its bracket names and the length it takes. The content never carries
-- the form's barred glyph, so `{{a}b}}` names no bracket the way the endpoint
-- grammar reads it, and a form whose close does not land at the first barred
-- glyph falls through to the next form the way the alternation does.
local function endpoint_bracket(rest)
    for _, form in ipairs(ENDPOINT_FORMS) do
        if rest:sub(1, #form.open) == form.open and #rest >= #form.open + #form.close then
            local barred_at = form.close:find(form.barred, 1, true)
            local first = rest:find(form.barred, #form.open + 1, true)
            if first ~= nil then
                local close_start = first - (barred_at - 1)
                if close_start >= #form.open + 1
                    and rest:sub(close_start, close_start + #form.close - 1) == form.close
                then
                    return {
                        label = rest:sub(#form.open + 1, close_start - 1),
                        shape = form.shape,
                        wide = close_start + #form.close - 1,
                    }
                end
            end
        end
    end
    return nil
end

-- The endpoint at the head of `text`: its id, the length it takes and the
-- bracket it carries, or nil for a text that names no endpoint.
local function endpoint_at(text)
    local id = text:match("^[A-Za-z0-9_.%-]+")
    if id == nil then
        return nil
    end
    local rest = text:sub(#id + 1)
    local bracket = endpoint_bracket(rest)
    if bracket == nil then
        return { id = id, wide = #id, label = "", shape = "" }
    end
    return { id = id, wide = #id + bracket.wide, label = bracket.label, shape = bracket.shape }
end

-- One end of an edge: its id, the label its bracket names and the shape that
-- bracket draws. A bare id carries none, so it draws the square box. `nil`
-- answers text that is not an endpoint whole.
local function flow_endpoint_of(text)
    local one = endpoint_at(text)
    if one == nil or one.wide ~= #text then
        return nil
    end
    return { id = one.id, label = one.label, shape = one.shape }
end

-- A statement's `&` groups: the text split on every `&` that stands outside a
-- bracket, paren or brace, each group trimmed. An `&` inside a label is that
-- label's own text, so it never splits.
local function flow_groups_of(text)
    local groups = {}
    local group = {}
    local depth = 0
    for _, char in ipairs(clusters(text)) do
        if char == "[" or char == "(" or char == "{" then
            depth = depth + 1
            group[#group + 1] = char
        elseif char == "]" or char == ")" or char == "}" then
            if depth > 0 then
                depth = depth - 1
            end
            group[#group + 1] = char
        elseif char == "&" and depth == 0 then
            groups[#groups + 1] = trim(table.concat(group))
            group = {}
        else
            group[#group + 1] = char
        end
    end
    groups[#groups + 1] = trim(table.concat(group))
    return groups
end

-- One edge as the pair record the caller reads: its two ends, the text between
-- them, the label and shape each endpoint names, whether its separator is dotted,
-- whether it is thick, and the glyph each end draws.
local function flow_pair_of(a, b, label, dashed, from_end, to_end, thick)
    local from = flow_endpoint_of(a)
    local to = flow_endpoint_of(b)
    if from == nil or to == nil then
        return nil
    end
    return {
        from = from.id,
        to = to.id,
        label = label,
        from_label = from.label,
        to_label = to.label,
        from_shape = from.shape,
        to_shape = to.shape,
        dashed = dashed,
        thick = thick or false,
        from_end = from_end or "none",
        to_end = to_end or "arrow",
    }
end

-- The nodes a bare statement declares: an endpoint, or — in a flowchart — every
-- member of a `&` list, each read as its own node. `nil` answers a statement
-- that declares no node.
local function flow_nodes_of(state, statement)
    local texts = flow_groups_of(statement)
    if state then
        texts = { statement }
    end
    local nodes = {}
    for _, text in ipairs(texts) do
        local node = flow_endpoint_of(text)
        if node == nil then
            return nil
        end
        nodes[#nodes + 1] = node
    end
    return nodes
end

-- The separator forms an edge statement may carry, in the order the reader tries
-- them. Each consumes the separator's own text and answers the label it names,
-- which is the empty string for a form that names none.
local function sep_pipe(rest, dashes)
    local label, at = rest:match("^%s*" .. dashes .. "%s*|([^|]*)|%s*()")
    if label == nil then
        return nil
    end
    return { label = label, consumed = at - 1 }
end

local function sep_solid_pipe(rest)
    return sep_pipe(rest, "%-%-+>")
end

local function sep_solid_label(rest)
    local label, at = rest:match("^%s*%-%-%s+([^-|]+)%s*%-%-+>%s*()")
    if label == nil then
        return nil
    end
    return { label = trim(label), consumed = at - 1 }
end

local function sep_thick_pipe(rest)
    return sep_pipe(rest, "==+>")
end

local function sep_thick_label(rest)
    local label, at = rest:match("^%s*==+%s+([^=|]+)%s*==+>%s*()")
    if label == nil then
        return nil
    end
    return { label = trim(label), consumed = at - 1 }
end

local function sep_thick_arrow(rest)
    local at = rest:match("^%s*==+>%s*()")
    if at == nil then
        return nil
    end
    return { label = "", consumed = at - 1 }
end

local function sep_thick_headless(rest)
    local at = rest:match("^%s*===+%s*()")
    if at == nil then
        return nil
    end
    return { label = "", consumed = at - 1 }
end

local function sep_dotted_label(rest)
    local label, at = rest:match("^%s*%-%.%s+([^.|%-]+)%s*%.%->%s*()")
    if label == nil then
        return nil
    end
    return { label = trim(label), consumed = at - 1 }
end

local function sep_dotted(rest)
    local at = rest:match("^%s*%-%.%->%s*()")
    if at == nil then
        return nil
    end
    return { label = "", consumed = at - 1 }
end

local function sep_dotted_pipe(rest)
    return sep_pipe(rest, "%-%.%->")
end

local function sep_solid_run(rest)
    local at = rest:match("^%s*%-%-+>?%s*()")
    if at == nil then
        return nil
    end
    return { label = "", consumed = at - 1 }
end

-- A separator that names a glyph at either end in place of the plain head: the
-- glyphs either side of the dash run, the `>` the run may carry, and an optional
-- pipe label after it.
local function sep_ended(rest)
    local at = 1 + #(rest:match("^%s*") or "")
    local left = ""
    local glyph = rest:sub(at, at)
    if glyph == "<" or glyph == "o" or glyph == "x" then
        left = glyph
        at = at + 1
    end
    local dash = nil
    local tail = rest:sub(at)
    if tail:sub(1, 2) == "--" then
        dash = "--"
        at = at + 2
    else
        local dotted = tail:match("^%-%.%-?")
        if dotted ~= nil then
            dash = dotted
            at = at + #dotted
        end
    end
    if dash == nil then
        return nil
    end
    local arrow = ""
    if rest:sub(at, at) == ">" then
        arrow = ">"
        at = at + 1
    end
    local right = ""
    glyph = rest:sub(at, at)
    if glyph == "o" or glyph == "x" then
        right = glyph
        at = at + 1
    end
    at = at + #(rest:sub(at):match("^%s*") or "")
    local label = ""
    if rest:sub(at, at) == "|" then
        local close = rest:find("|", at + 1, true)
        if close == nil then
            return nil
        end
        label = rest:sub(at + 1, close - 1)
        at = close + 1
    end
    at = at + #(rest:sub(at):match("^%s*") or "")
    return { left = left, dash = dash, arrow = arrow, right = right, label = label, consumed = at - 1 }
end

-- A statement read as one edge: its two ends and the separator between them, or
-- nil for a statement that names no such edge. Each end answers the text it was
-- written as, bracket and all, so the label and shape it names ride the pair. The
-- target end takes the whole remainder of the statement, the way the anchored
-- grammars read it.
local function edge_of(statement, matcher)
    local from = endpoint_at(statement)
    if from == nil then
        return nil
    end
    local rest = statement:sub(from.wide + 1)
    local sep = matcher(rest)
    if sep == nil then
        return nil
    end
    local tail = rest:sub(sep.consumed + 1)
    local to = endpoint_at(tail)
    if to == nil or to.wide ~= #tail then
        return nil
    end
    return statement:sub(1, from.wide), tail, sep
end

-- The two ends the glyphs either side of a separator name, or nil for a
-- separator this renderer draws as no end form.
local END_PAIRS = {
    { left = "<", dash = "--", arrow = ">", right = "", from = "arrow", to = "arrow", dashed = false },
    { left = "<", dash = "--", arrow = "", right = "", from = "arrow", to = "none", dashed = false },
    { left = "o", dash = "--", arrow = "", right = "o", from = "circle", to = "circle", dashed = false },
    { left = "x", dash = "--", arrow = "", right = "x", from = "cross", to = "cross", dashed = false },
    { left = "", dash = "--", arrow = "", right = "o", from = "none", to = "circle", dashed = false },
    { left = "", dash = "--", arrow = "", right = "x", from = "none", to = "cross", dashed = false },
    { left = "o", dash = "--", arrow = ">", right = "o", from = "circle", to = "circle", dashed = false },
    { left = "x", dash = "--", arrow = ">", right = "x", from = "cross", to = "cross", dashed = false },
    { left = "o", dash = "--", arrow = ">", right = "x", from = "circle", to = "cross", dashed = false },
    { left = "<", dash = "-.-", arrow = ">", right = "", from = "arrow", to = "arrow", dashed = true },
    { left = "", dash = "-.-", arrow = "", right = "", from = "none", to = "none", dashed = true },
    { left = "o", dash = "-.", arrow = "", right = "o", from = "circle", to = "circle", dashed = true },
    { left = "x", dash = "-.", arrow = "", right = "x", from = "cross", to = "cross", dashed = true },
    { left = "o", dash = "-.-", arrow = ">", right = "", from = "circle", to = "arrow", dashed = true },
    { left = "x", dash = "-.-", arrow = ">", right = "", from = "cross", to = "arrow", dashed = true },
}

local function flow_end_pair(left, dash, arrow, right)
    for _, one in ipairs(END_PAIRS) do
        if one.left == left and one.dash == dash and one.arrow == arrow and one.right == right then
            return { from = one.from, to = one.to, dashed = one.dashed }
        end
    end
    return nil
end

-- The adjacent pairs of a statement read as a plain chain of endpoints, or nil
-- for a statement with no arrow or one whose text is not a chain of endpoints
-- alone. A separator that carries no `>` draws no head at its target.
local function flow_chain_of(statement)
    if statement:find("%-%-") == nil then
        return nil
    end
    local replaced = statement:gsub("%s*%-%-+>?%s*", "\1")
    local texts = {}
    for _, part in ipairs(split_row(replaced, "\1")) do
        texts[#texts + 1] = trim(part)
    end
    local arrowed = {}
    for arrow in statement:gmatch("%s*%-%-+(>?)%s*") do
        arrowed[#arrowed + 1] = arrow ~= ""
    end
    local ends = {}
    for _, text in ipairs(texts) do
        if text == "" then
            return nil
        end
        local one = flow_endpoint_of(text)
        if one == nil then
            return nil
        end
        ends[#ends + 1] = one
    end
    local out = {}
    for index = 1, #ends - 1 do
        local from = ends[index]
        local to = ends[index + 1]
        out[#out + 1] = {
            from = from.id,
            to = to.id,
            label = "",
            from_label = from.label,
            to_label = to.label,
            from_shape = from.shape,
            to_shape = to.shape,
            dashed = false,
            thick = false,
            from_end = "none",
            to_end = arrowed[index] and "arrow" or "none",
        }
    end
    return out
end

-- One side of a `&` list as the endpoint texts it names, or nil when a group is
-- not an endpoint.
local function side_of(text)
    local groups = flow_groups_of(text)
    for _, group in ipairs(groups) do
        if flow_endpoint_of(group) == nil then
            return nil
        end
    end
    return groups
end

-- The end of each endpoint a `&` list names: the endpoints a separator can stand
-- after, read left to right.
local function list_side_ends(text)
    local ends = {}
    local at = 1
    while true do
        local one = endpoint_at(text:sub(at))
        if one == nil then
            break
        end
        at = at + one.wide
        ends[#ends + 1] = at - 1
        local gap = text:sub(at):match("^%s*&%s*")
        if gap == nil then
            break
        end
        at = at + #gap
    end
    return ends
end

-- The separator forms a `&`-list statement may carry between its two sides, in
-- the order the reader tries them.
local LIST_FORMS = {
    { dashed = false, matcher = sep_solid_pipe },
    { dashed = false, matcher = sep_solid_label },
    { dashed = true, matcher = sep_dotted_label },
    { dashed = true, matcher = sep_dotted_pipe },
    { dashed = true, matcher = sep_dotted },
    { dashed = false, matcher = sep_solid_run },
}

-- The pairs a `&`-list statement declares: every endpoint on one side of its
-- separator joined to every endpoint on the other, each pair keeping the label
-- the separator writes.
local function flow_list_pairs_of(statement)
    if #flow_groups_of(statement) < 2 then
        return nil
    end
    local ends = list_side_ends(statement)
    for _, form in ipairs(LIST_FORMS) do
        for index = #ends, 1, -1 do
            local a_end = ends[index]
            local rest = statement:sub(a_end + 1)
            local sep = form.matcher(rest)
            if sep ~= nil then
                local from_side = side_of(statement:sub(1, a_end))
                local to_side = side_of(rest:sub(sep.consumed + 1))
                if from_side ~= nil and to_side ~= nil and #from_side + #to_side >= 2 then
                    local out = {}
                    for _, from in ipairs(from_side) do
                        for _, to in ipairs(to_side) do
                            local pair = flow_pair_of(from, to, sep.label, form.dashed)
                            if pair == nil then
                                return nil
                            end
                            out[#out + 1] = pair
                        end
                    end
                    return out
                end
            end
        end
    end
    return nil
end

-- One edge of a statement read with `matcher`, as the pair list the caller
-- reads. The first answer says the statement was that form at all, so a form
-- whose endpoints refuse the pair stops the read instead of falling through to
-- the next form.
local function edge_pairs(statement, matcher, label_of, dashed, from_end, to_end, thick)
    local a, b, sep = edge_of(statement, matcher)
    if a == nil then
        return false
    end
    local pair = flow_pair_of(a, b, label_of(sep), dashed, from_end, to_end, thick)
    if pair == nil then
        return true, nil
    end
    return true, { pair }
end

local function sep_label(sep)
    return sep.label
end

local function sep_no_label()
    return ""
end

-- The edges one statement declares, as its adjacent pairs, or nil for a
-- statement that declares no edge. The thick, dotted and end-glyph forms are the
-- flowchart's own: a state diagram reads the statement with none of them.
local function flow_edges_of(statement, state)
    local matched, list = edge_pairs(statement, sep_solid_pipe, sep_label, false)
    if matched then
        return list
    end
    matched, list = edge_pairs(statement, sep_solid_label, sep_label, false)
    if matched then
        return list
    end
    if not state then
        matched, list = edge_pairs(statement, sep_thick_pipe, sep_label, false, "none", "arrow", true)
        if matched then
            return list
        end
        matched, list = edge_pairs(statement, sep_thick_label, sep_label, false, "none", "arrow", true)
        if matched then
            return list
        end
        matched, list = edge_pairs(statement, sep_thick_arrow, sep_no_label, false, "none", "arrow", true)
        if matched then
            return list
        end
        matched, list = edge_pairs(statement, sep_thick_headless, sep_no_label, false, "none", "none", true)
        if matched then
            return list
        end
        matched, list = edge_pairs(statement, sep_dotted_label, sep_label, true)
        if matched then
            return list
        end
        matched, list = edge_pairs(statement, sep_dotted, sep_no_label, true)
        if matched then
            return list
        end
        matched, list = edge_pairs(statement, sep_dotted_pipe, sep_label, true)
        if matched then
            return list
        end
        local a, b, sep = edge_of(statement, sep_ended)
        if a ~= nil then
            local ends = flow_end_pair(sep.left, sep.dash, sep.arrow, sep.right)
            if ends ~= nil then
                local pair = flow_pair_of(a, b, sep.label, ends.dashed, ends.from, ends.to)
                if pair == nil then
                    return nil
                end
                return { pair }
            end
        end
        local listed = flow_list_pairs_of(statement)
        if listed ~= nil then
            return listed
        end
    end
    return flow_chain_of(statement)
end

-- ─── state grammar ─────────────────────────────────────────────────────────

-- The two glyphs a state diagram's `[*]` names: the initial pseudo-state and the
-- final one. Any other `[*]` outside a state diagram is unaccepted syntax.
local STATE_START = "●"
local STATE_FINAL = "◉"

-- The `[*]` marker a node id names, or `""` for an id that names none. A marker
-- inside a composite carries that composite's id as its prefix, so an inner
-- start is never the start its enclosing scope declared.
local function flow_pseudo_kind(name)
    if name == "__start" or name:sub(-#".__start") == ".__start" then
        return "__start"
    end
    if name == "__final" or name:sub(-#".__final") == ".__final" then
        return "__final"
    end
    return ""
end

-- The id `scope` gives a `[*]` marker: the root scope names it plainly, and a
-- composite prefixes it with its own id.
local function flow_pseudo_id(scope, which)
    if scope == "" then
        return which
    end
    return scope .. "." .. which
end

-- The statement with its `[*]` pseudo-states named in `scope`, or nil when it
-- carries one only a state diagram may write.
local function flow_mark_state(state, scope, statement)
    if state then
        local start = flow_pseudo_id(scope, "__start")
        local final = flow_pseudo_id(scope, "__final")
        if statement == "[*]" then
            return start
        elseif statement:sub(1, 3) == "[*]" then
            return (statement:gsub("%[%*%]", function() return start end))
        elseif statement:sub(-3) == "[*]" then
            return (statement:gsub("%[%*%]", function() return final end))
        elseif statement:find("[*]", 1, true) ~= nil then
            return nil
        end
        return statement
    end
    if statement:find("[*]", 1, true) ~= nil then
        return nil
    end
    return statement
end

-- The one-row bar a state annotation declares: `state <id> <<fork>>` and
-- `state <id> <<join>>` name a node their transitions enter and leave, which the
-- card draws as a double-line run instead of a box. nil answers a statement that
-- declares no bar; every other stereotype stays unaccepted syntax.
local function flow_bar_of(statement)
    local id, kind = statement:match("^state%s+([A-Za-z0-9_.%-]+)%s*<<(%a+)>>$")
    if id == nil then
        return nil
    end
    if kind ~= "fork" and kind ~= "join" then
        return nil
    end
    return { id = id, bar = kind }
end

-- The state annotation a single-line `note` names: the state it is attached to
-- and the text it shows. `note left of <id> : <text>` and `note right of <id> :
-- <text>` read alike, because the card draws the note under its state either
-- way. nil answers every other form, so such a statement stays unaccepted.
local function flow_note_of(statement)
    local kept, id, text = statement:match("^note%s+(%a+)%s+of%s+([A-Za-z0-9_.%-]+)%s*:%s*(.+)$")
    if kept == nil then
        return nil
    end
    if kept ~= "left" and kept ~= "right" then
        return nil
    end
    local shown = trim(text)
    if shown == "" then
        return nil
    end
    return { state = id, text = shown }
end

-- A composite state's opening token: the id `state <id> {` declares, or nil for
-- a statement that opens no composite scope.
local function flow_composite_of(statement)
    local id = statement:match("^state%s+([A-Za-z0-9_.%-]+)%s*{$")
    if id == nil then
        return nil
    end
    return { id = id }
end

-- Whether a statement is the close token of a composite scope.
local function flow_composite_end(statement)
    return statement == "}"
end

-- ─── declared lines ─────────────────────────────────────────────────────────

-- The statement split at the first colon that trails a chain of endpoints: the
-- edge text before it, and the transition label after it, trimmed. nil answers a
-- statement with no such colon, and also one whose edge text names a chain of
-- more than one transition or carries a flowchart label form: neither has a
-- single transition to hang the text on, so the statement stays unaccepted.
local function flow_label_split(state, scope, statement)
    if statement:find(":", 1, true) == nil then
        return nil
    end
    local texts = split_row(statement, ":")
    local last = #texts - 1
    for index = 0, last - 1 do
        local edges = trim(table.concat(texts, ":", 1, index + 1))
        local label = trim(table.concat(texts, ":", index + 2))
        local marked = flow_mark_state(state, scope, edges)
        if marked ~= nil then
            local pairs_of = flow_chain_of(marked)
            if pairs_of ~= nil then
                if #pairs_of ~= 1 then
                    return nil
                end
                return { edges = edges, label = label }
            end
        end
    end
    return nil
end

-- The node a state statement declares in words: the bar a `state <id> <<fork>>`
-- or `state <id> <<join>>` annotation names, the alias `state <id> as <alias>`
-- or `state "<text>" as <id>` gives a state, or the description a
-- `<id> : <text>` line trails. nil answers a statement that declares no node — the
-- transition forms among them, which keep their own readers.
local function flow_declared_of(statement)
    local bar = flow_bar_of(statement)
    if bar ~= nil then
        return { id = bar.id, label = "", bar = bar.bar }
    end
    local id, text = statement:match("^state%s+([A-Za-z0-9_.%-]+)%s+as%s+([^<>\"{}%[]+)$")
    if id ~= nil then
        local shown = trim(text)
        if shown ~= "" then
            return { id = id, label = shown, bar = "" }
        end
    end
    local quoted, qid = statement:match("^state%s+\"([^\"]+)\"%s+as%s+([A-Za-z0-9_.%-]+)$")
    if quoted ~= nil then
        local shown = trim(quoted)
        if shown ~= "" then
            return { id = qid, label = shown, bar = "" }
        end
    end
    if statement:find("%-%-") ~= nil then
        return nil
    end
    local did, dtext = statement:match("^([A-Za-z0-9_.%-]+)%s*:%s*(.+)$")
    if did == nil then
        return nil
    end
    local shown = trim(dtext)
    if shown == "" then
        return nil
    end
    return { id = did, label = shown, bar = "" }
end

-- ─── graph assembly ─────────────────────────────────────────────────────────

-- One statement prepared for the graph reader: the text its endpoints are read
-- from — a state diagram's colon label split off, then its `[*]` markers named in
-- `scope` — the label that split found, and whether it found one. A state
-- statement that declares its node in words answers the node itself in
-- `declared`, with the text its id; one that annotates a state answers the note
-- itself, declaring no node. nil answers a statement the dialect does not accept.
local function flow_prepared_of(state, scope, statement)
    -- The `--` concurrency separator splits a scope into parallel regions this
    -- renderer does not draw; the statement is unaccepted, so the block rejects.
    if state and statement == "--" then
        return nil
    end
    local note = nil
    if state then
        note = flow_note_of(statement)
    end
    if note ~= nil then
        return { text = "", label = "", split = false, declared = nil, note = note }
    end
    local declared = nil
    if state then
        declared = flow_declared_of(statement)
    end
    if declared ~= nil then
        return { text = declared.id, label = "", split = false, declared = declared }
    end
    local split = nil
    if state then
        split = flow_label_split(state, scope, statement)
    end
    local text = statement
    if split ~= nil then
        text = split.edges
    end
    local marked = flow_mark_state(state, scope, text)
    if marked == nil then
        return nil
    end
    return {
        text = marked,
        label = split ~= nil and split.label or "",
        split = split ~= nil,
        declared = nil,
    }
end

-- A graph record carrying its notes, or the record alone when the block carried
-- none: the empty case stays out of the data, so a card without notes is the
-- record it always was.
local function flow_noted(graph, notes)
    if #notes == 0 then
        return graph
    end
    graph.notes = notes
    return graph
end

-- The labels, shapes and bars a graph's nodes carry: the name a bracket gave, the
-- pseudo-state glyphs a state diagram shows, or the id itself, beside the shape
-- the id's bracket draws and the bar an annotation declared for it.
local function flow_labelled(state, nodes, named, shaped, barred)
    local out = {}
    for _, name in ipairs(nodes) do
        local label = named[name] or ""
        local pseudo = flow_pseudo_kind(name)
        local shown = label
        if label == "" then
            if state and pseudo == "__start" then
                shown = STATE_START
            elseif state and pseudo == "__final" then
                shown = STATE_FINAL
            else
                shown = name
            end
        end
        out[#out + 1] = {
            name = name,
            label = shown,
            shape = shaped[name] or "",
            bar = barred[name] or "",
        }
    end
    return out
end

-- The statements of one scope as a plain graph: the ids it names in first-seen
-- order, the labels they carry, the shape each id's bracket draws, the bar an
-- annotation declares for an id, its edges, and the notes the block attaches to
-- its states. A statement this renderer does not accept throws, carrying the
-- statement, the physical line that wrote it, and the family the block declared.
local function flow_graph_of(state, family, scope, entries)
    local nodes = {}
    local seen = {}
    local named, shaped, barred = {}, {}, {}
    local notes, edges = {}, {}

    local function add_node(name)
        if not seen[name] then
            seen[name] = true
            nodes[#nodes + 1] = name
        end
    end

    for _, entry in ipairs(entries) do
        local statement = entry.statement
        local line = entry.line
        local prepared = flow_prepared_of(state, scope, statement)
        if prepared == nil then
            error(string.format(
                "  line %d: %s\n  why: not a recognizable %s statement",
                line, statement, family
            ), 0)
        end
        if prepared.note ~= nil then
            notes[#notes + 1] = prepared.note
        else
            local marked = prepared.text
            local declared = prepared.declared
            local read = nil
            if declared == nil then
                read = flow_edges_of(marked, state)
            end
            if read ~= nil then
                for _, pair in ipairs(read) do
                    local from = pair.from
                    local to = pair.to
                    if not state and from == to then
                        error(string.format(
                            "  line %d: %s\n  why: the edge connects %s to itself",
                            line, statement, from
                        ), 0)
                    end
                    local label = pair.label
                    if prepared.split then
                        label = prepared.label
                    end
                    add_node(from)
                    add_node(to)
                    if pair.from_label ~= "" then
                        named[from] = pair.from_label
                    end
                    if pair.to_label ~= "" then
                        named[to] = pair.to_label
                    end
                    if pair.from_shape ~= "" then
                        shaped[from] = pair.from_shape
                    end
                    if pair.to_shape ~= "" then
                        shaped[to] = pair.to_shape
                    end
                    edges[#edges + 1] = {
                        from = from,
                        to = to,
                        label = label,
                        dashed = pair.dashed or false,
                        thick = pair.thick or false,
                        from_end = pair.from_end or "none",
                        to_end = pair.to_end or "arrow",
                    }
                end
            else
                local declared_nodes = nil
                if declared == nil then
                    declared_nodes = flow_nodes_of(state, marked)
                else
                    declared_nodes = { declared }
                end
                if declared_nodes == nil or #declared_nodes == 0 then
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable %s statement",
                        line, statement, family
                    ), 0)
                end
                for _, node in ipairs(declared_nodes) do
                    add_node(node.id)
                    if node.label ~= "" then
                        named[node.id] = node.label
                    end
                    local node_shape = node.shape or ""
                    if node_shape ~= "" then
                        shaped[node.id] = node_shape
                    end
                    local node_bar = node.bar or ""
                    if node_bar ~= "" then
                        barred[node.id] = node_bar
                    end
                end
            end
        end
    end
    return flow_noted({
        nodes = nodes,
        named = named,
        shaped = shaped,
        barred = barred,
        edges = edges,
    }, notes)
end

-- ─── containers ─────────────────────────────────────────────────────────────

-- The directions a flowchart header may name. A header that omits one flows top
-- to bottom, which is mermaid's own default.
local FLOW_DIRECTIONS = { "LR", "RL", "TB", "BT" }

-- One container header: its id and the title a bracket names (quotes stripped),
-- or nil for a statement that opens no container.
local function flow_container_of(statement)
    local id, rest = statement:match("^subgraph%s+([A-Za-z0-9_.%-]+)(.*)$")
    if id == nil then
        return nil
    end
    local raw = ""
    if rest ~= "" then
        local title = rest:match("^%s*%[([^%]]*)%]$")
        if title == nil then
            return nil
        end
        raw = trim(title)
    end
    local quoted = #raw > 1 and raw:sub(1, 1) == "\"" and raw:sub(-1) == "\""
    if quoted then
        raw = raw:sub(2, #raw - 1)
    end
    return { id = id, title = raw }
end

-- Whether a statement is a styling line the family accepts and ignores.
local function flow_style_of(statement)
    return statement:sub(1, 6) == "style " or statement:sub(1, 9) == "classDef "
end

-- The direction a `direction` line names, or nil for any other statement. An
-- argument outside the four names is not a direction line: it reads as a plain
-- statement and is unaccepted.
local function flow_direction_of(statement)
    local dir = statement:match("^direction%s+(%S+)$")
    if dir == nil then
        return nil
    end
    local named = dir:upper()
    if not holds(FLOW_DIRECTIONS, named) then
        return nil
    end
    return named
end

-- The statements of a block as a tree of scopes: the root's own statements and
-- its nested containers. A flowchart pairs a `subgraph` header with `end`; a state
-- diagram pairs a `state <id> {` header with `}`. A block whose container grammar
-- is not well formed throws: a close token with no open container, an unclosed
-- container, a `direction` line outside a container, an unknown `direction`
-- argument. Every entry carries the statement the block wrote and its physical
-- line, so a reject names both; an unclosed scope names the opener it was handed.
local function flow_tree_read(state, statements, at, inner, opener)
    local total = #statements
    local own, children = {}, {}
    local dir = ""
    local index = at
    while index <= total do
        local entry = statements[index]
        local statement = entry.statement
        local line = entry.line
        local head = nil
        if state then
            head = flow_composite_of(statement)
        else
            head = flow_container_of(statement)
        end
        if head ~= nil then
            local sub = flow_tree_read(state, statements, index + 1, true, entry)
            children[#children + 1] = {
                id = head.id,
                title = state and "" or head.title,
                line = line,
                dir = sub.dir,
                own = sub.own,
                children = sub.children,
            }
            index = sub.next
        else
            local shut = state and flow_composite_end(statement) or (statement == "end")
            if shut then
                if not inner then
                    local scope = state and "composite state" or "subgraph"
                    error(string.format(
                        "  line %d: %s\n  why: no %s to close",
                        line, statement, scope
                    ), 0)
                end
                return { own = own, children = children, dir = dir, next = index + 1 }
            end
            local skipped = false
            if not state then
                if flow_style_of(statement) then
                    skipped = true
                else
                    local named = flow_direction_of(statement)
                    if named ~= nil then
                        if not inner then
                            error(string.format(
                                "  line %d: %s\n  why: direction outside a subgraph",
                                line, statement
                            ), 0)
                        end
                        dir = named
                        skipped = true
                    elseif statement:sub(1, 10) == "direction " then
                        error(string.format(
                            "  line %d: %s\n  why: unknown direction",
                            line, statement
                        ), 0)
                    end
                end
            end
            if skipped then
                index = index + 1
            else
                own[#own + 1] = entry
                index = index + 1
            end
        end
    end
    if inner then
        local scope = state and "composite state" or "subgraph"
        error(string.format(
            "  line %d: %s\n  why: %s never closed",
            opener.line, opener.statement, scope
        ), 0)
    end
    return { own = own, children = children, dir = dir, next = index }
end

-- Every container id a tree opens, at any depth, beside the physical line of the
-- statement that opened it.
local function flow_tree_ids(tree)
    local out = {}
    for _, child in ipairs(tree.children) do
        out[#out + 1] = { id = child.id, line = child.line }
        for _, one in ipairs(flow_tree_ids(child)) do
            out[#out + 1] = one
        end
    end
    return out
end

-- Every scope key a container's subtree holds: its own id and its descendants'.
local function flow_scope_keys(node)
    local out = { node.id }
    for _, child in ipairs(node.children or {}) do
        for _, key in ipairs(flow_scope_keys(child)) do
            out[#out + 1] = key
        end
    end
    return out
end

-- Every id a tree declares as a bare node, at any depth, beside the physical line
-- of the statement that declared it. A flowchart's `&` list declares every
-- member, and a state diagram's alias and description lines name their node in
-- words, so the node the `declared` marker carries enters here too.
local function flow_tree_bare(state, tree)
    local out = {}
    for _, entry in ipairs(tree.own) do
        local statement = entry.statement
        local line = entry.line
        local nodes = flow_nodes_of(state, statement)
        for _, node in ipairs(nodes or {}) do
            out[#out + 1] = { id = node.id, line = line }
        end
        if state then
            local prepared = flow_prepared_of(state, "", statement)
            local declared = nil
            if prepared ~= nil then
                declared = prepared.declared
            end
            if declared ~= nil then
                out[#out + 1] = { id = declared.id, line = line }
            end
        end
    end
    for _, child in ipairs(tree.children) do
        for _, one in ipairs(flow_tree_bare(state, child)) do
            out[#out + 1] = one
        end
    end
    return out
end

-- The statement tree of a block, with the id rules checked: no container id may
-- open twice, and no container id may also be declared a member. A block that
-- breaks one of them throws, naming the line that did.
local function flow_tree_of(state, statements)
    local tree = flow_tree_read(state, statements, 1, false, {})
    local opened = {}
    for _, entry in ipairs(flow_tree_ids(tree)) do
        if holds(opened, entry.id) then
            error(string.format(
                "  line %d: %s\n  why: container declared twice",
                entry.line, entry.id
            ), 0)
        end
        opened[#opened + 1] = entry.id
    end
    for _, entry in ipairs(flow_tree_bare(state, tree)) do
        if holds(opened, entry.id) then
            error(string.format(
                "  line %d: %s\n  why: container id declared as a member",
                entry.line, entry.id
            ), 0)
        end
    end
    return { own = tree.own, children = tree.children }
end

-- Every node id a container record holds, at any depth.
local function flow_deep_names(cluster)
    local out = {}
    for _, node in ipairs(cluster.nodes) do
        out[#out + 1] = node.name
    end
    for _, child in ipairs(cluster.clusters or {}) do
        out[#out + 1] = child.id
        for _, name in ipairs(flow_deep_names(child)) do
            out[#out + 1] = name
        end
    end
    return out
end

-- The ids a statement names: the endpoints of its edges, or the node it declares.
-- The statement is prepared the way the graph reader prepares it, so the ids a
-- state diagram's `[*]` markers and colon labels claim are the ids the picture
-- draws.
local function flow_ids_of(state, scope, statement)
    local prepared = flow_prepared_of(state, scope, statement)
    if prepared == nil then
        return {}
    end
    local text = prepared.text
    local read = flow_edges_of(text, state)
    local out = {}
    if read ~= nil then
        for _, pair in ipairs(read) do
            out[#out + 1] = pair.from
            out[#out + 1] = pair.to
        end
        return out
    end
    local nodes = flow_nodes_of(state, text)
    if nodes == nil then
        return {}
    end
    for _, node in ipairs(nodes) do
        out[#out + 1] = node.id
    end
    return out
end

-- Every claim a tree makes on an id: the scope that names it, and the physical
-- line of the statement that names it. A container header claims its own id for
-- the scope that holds the header, so a container id is never claimable as a
-- member by an edge endpoint.
local function flow_claims_of(state, tree, key, containers)
    local out = {}
    for _, entry in ipairs(tree.own) do
        for _, id in ipairs(flow_ids_of(state, key, entry.statement)) do
            if not holds(containers, id) then
                out[#out + 1] = { line = entry.line, id = id, key = key }
            end
        end
    end
    for _, child in ipairs(tree.children) do
        out[#out + 1] = { line = child.line, id = child.id, key = key }
        for _, one in ipairs(flow_claims_of(state, child, child.id, containers)) do
            out[#out + 1] = one
        end
    end
    return out
end

-- The scope each id belongs to: the scope whose statement names it first in the
-- block, and the scope holding the header for a container id. An id a container
-- names first is a member of that container even when an enclosing scope names it
-- too; the later mention is a boundary-edge endpoint.
local function flow_owners_of(state, tree)
    local containers = {}
    for _, entry in ipairs(flow_tree_ids(tree)) do
        containers[#containers + 1] = entry.id
    end
    local claims = flow_claims_of(state, tree, "", containers)
    local order = {}
    for index = 1, #claims do
        order[index] = index
    end
    table.sort(order, function(left, right)
        local a = claims[left]
        local b = claims[right]
        if a.line == b.line then
            return left < right
        end
        return a.line < b.line
    end)
    local owners = {}
    for _, index in ipairs(order) do
        local claim = claims[index]
        if owners[claim.id] == nil then
            owners[claim.id] = claim.key
        end
    end
    return owners
end

-- One scope's graph: the ids it owns (first mention wins, see `flow_owners_of`)
-- plus its child containers, whose ids enter the node set as super-nodes. An
-- edge that names an id an enclosing scope owns leaves the scope with its `up`
-- edges; an edge that names an id a child owns anchors at that child's wall; an
-- edge whose two ends one child scope owns is handed down and drawn inside that
-- wall; an edge whose two ends belong to other scopes is spilled up until it
-- reaches the deepest scope holding both ends. The outermost scope that declares
-- no node at all throws, naming the block's header line.
local function flow_group_of(state, family, dir, group, inner, key, owners, restated, header_line)
    local plain = flow_graph_of(state, family, key, group.own or {})
    local notes = plain.notes or {}
    local scopes = {}
    for _, child in ipairs(group.children or {}) do
        scopes[#scopes + 1] = { id = child.id, keys = flow_scope_keys(child) }
    end
    local below = {}
    for _, scope in ipairs(scopes) do
        for _, one in ipairs(scope.keys) do
            below[#below + 1] = one
        end
    end
    -- Every scope a child owns, and the edges whose two ends belong to one of
    -- them. A member-to-member edge restated outside its wall belongs inside, so
    -- each such edge is handed down to the child that owns both of its ends.
    local hand = {}
    for _, scope in ipairs(scopes) do
        local mine = {}
        for _, edge in ipairs(joined(plain.edges, restated)) do
            local of = owners[edge.from] or key
            local ot = owners[edge.to] or key
            if of == ot and holds(scope.keys, of) then
                mine[#mine + 1] = edge
            end
        end
        hand[scope.id] = mine
    end
    local clusters = {}
    local ups = {}
    for _, child in ipairs(group.children or {}) do
        local child_dir = dir
        if child.dir ~= nil and child.dir ~= "" then
            child_dir = child.dir
        end
        local sub = flow_group_of(
            state,
            family,
            child_dir,
            { own = child.own, children = child.children },
            true,
            child.id,
            owners,
            hand[child.id] or {},
            header_line
        )
        local title = child.title
        if title == nil or title == "" then
            title = child.id
        end
        clusters[#clusters + 1] = flow_noted({
            id = child.id,
            title = title,
            dir = child_dir,
            state = state,
            nodes = sub.nodes,
            edges = sub.edges,
            clusters = sub.clusters,
        }, sub.notes or {})
        ups[#ups + 1] = sub.up
    end
    -- An edge a child spilled whose two ends one deeper scope holds belongs inside
    -- that scope's wall: it joins that cluster's edges instead of lifting here.
    local spilled = {}
    for _, up in ipairs(ups) do
        for _, edge in ipairs(up) do
            spilled[#spilled + 1] = edge
        end
    end
    local carried_up, echo = {}, {}
    for _, edge in ipairs(spilled) do
        local of = owners[edge.from] or key
        local ot = owners[edge.to] or key
        if of == ot and of ~= key and holds(below, of) then
            for _, cluster in ipairs(clusters) do
                if cluster.id == of then
                    cluster.edges[#cluster.edges + 1] = {
                        from = edge.from,
                        to = edge.to,
                        label = edge.label,
                        dashed = edge.dashed or false,
                        thick = edge.thick or false,
                        from_end = edge.from_end or "none",
                        to_end = edge.to_end or "arrow",
                    }
                end
            end
        else
            carried_up[#carried_up + 1] = edge
            -- An edge this scope owns is drawn in its card here: it is spent, so
            -- it is not echoed on, where an enclosing scope would append it again.
            if not (of == key and ot == key) then
                echo[#echo + 1] = edge
            end
        end
    end

    -- ─── the scope's own edges and nodes ───
    local holder = {}
    for _, cluster in ipairs(clusters) do
        for _, name in ipairs(flow_deep_names(cluster)) do
            holder[name] = cluster.id
        end
    end
    local internal, spill = {}, {}
    for _, edge in ipairs(plain.edges) do
        local of = owners[edge.from] or key
        local ot = owners[edge.to] or key
        -- The edge's two ends are one child scope's: it is drawn inside that wall,
        -- so it neither lifts to a self-edge here nor spills outward.
        if not (of == ot and holds(below, of)) then
            -- An end this scope does not own and no child holds belongs to another
            -- scope: the edge leaves this card and lives at the deepest scope
            -- holding both ends, where it anchors at the walls it crosses.
            local outside = ((of ~= key) and not holds(below, of))
                or ((ot ~= key) and not holds(below, ot))
            if outside then
                spill[#spill + 1] = edge
            else
                internal[#internal + 1] = edge
            end
        end
    end
    -- A restated edge this scope owns is internal here; one a deeper scope owns
    -- was already handed further down the tree and is not drawn at this level.
    local kept = {}
    for _, edge in ipairs(restated) do
        local of = owners[edge.from] or key
        local ot = owners[edge.to] or key
        if of == key and ot == key then
            kept[#kept + 1] = edge
        end
    end
    local spread = joined(joined(internal, carried_up), kept)
    local edges = {}
    for _, edge in ipairs(spread) do
        edges[#edges + 1] = {
            from = holder[edge.from] or edge.from,
            to = holder[edge.to] or edge.to,
            label = edge.label,
            dashed = edge.dashed or false,
            thick = edge.thick or false,
            from_end = edge.from_end or "none",
            to_end = edge.to_end or "arrow",
        }
    end
    local up = {}
    if inner then
        for _, edge in ipairs(spill) do
            up[#up + 1] = edge
        end
        for _, edge in ipairs(echo) do
            up[#up + 1] = edge
        end
    end
    local names = {}
    for _, name in ipairs(plain.nodes) do
        if (owners[name] or key) == key then
            names[#names + 1] = name
        end
    end
    for _, cluster in ipairs(clusters) do
        if not holds(names, cluster.id) then
            names[#names + 1] = cluster.id
        end
    end
    if #names == 0 then
        if inner then
            return flow_noted({ nodes = {}, edges = {}, clusters = {}, up = up }, notes)
        end
        error(string.format("  line %d\n  why: no nodes declared", header_line), 0)
    end
    -- The labels this scope's own nodes carry, read the way the family's flat pass
    -- reads them: a state diagram's markers show their glyphs, and a member keeps
    -- the bracket shape and the bar its scope declared for it.
    local shown_of, shape_of, bar_of = {}, {}, {}
    for _, node in ipairs(flow_labelled(
        state,
        plain.nodes,
        plain.named,
        plain.shaped or {},
        plain.barred or {}
    )) do
        shown_of[node.name] = node.label
        shape_of[node.name] = node.shape
        bar_of[node.name] = node.bar
    end
    local labelled = {}
    for _, name in ipairs(names) do
        local cluster = nil
        for _, one in ipairs(clusters) do
            if one.id == name then
                cluster = one
                break
            end
        end
        local shown = shown_of[name] or name
        if cluster ~= nil then
            shown = cluster.title
        end
        labelled[#labelled + 1] = {
            name = name,
            label = shown,
            shape = shape_of[name] or "",
            bar = bar_of[name] or "",
        }
    end
    return flow_noted({ nodes = labelled, edges = edges, clusters = clusters, up = up }, notes)
end

-- ─── dialect statements ───────────────────────────────────────────────────

-- The label a dialect declaration names, as the card shows it: trimmed, and the
-- quotes a quoted label wraps stripped, which is the rule a container title
-- reads by. A block reads its own labels by the same rule.
local plain_label

-- The three dialect translators the flowchart parse calls: each rewrites a
-- dialect's statements into the flowchart statements the engine already reads,
-- every rewritten statement keeping the physical line it was written on.
local usecase_of
local agentflow_of
local architecture_of

do
    plain_label = function(text)
        local written = trim(text)
        if #written > 1 and written:sub(1, 1) == '"' and written:sub(-1) == '"' then
            return written:sub(2, -2)
        end
        return written
    end

    -- The container a `systemBoundary` header opens: the `subgraph` header the
    -- tree reader pairs with `end`, carrying the id and the title as written.
    -- `nil` answers a statement that opens no boundary, a malformed one included
    -- — it passes through and the flow grammar rejects it under the family.
    local function usecase_boundary_of(statement)
        local id, title = statement:match("^systemBoundary%s+([A-Za-z0-9_.%-]+)(%s*%[[^%]]*%])$")
        if id == nil then
            id = statement:match("^systemBoundary%s+([A-Za-z0-9_.%-]+)$")
            title = ""
        end
        if id == nil then
            return nil
        end
        return "subgraph " .. id .. title
    end

    -- The node an `actor` declaration names: the square box the flow grammar draws
    -- for an id, labelled with the text behind `as` when the declaration carries
    -- one. The text is quoted or bare, the quotes stripped the way a container
    -- title's are, and a declaration whose text is empty answers `nil` so it
    -- passes through unread.
    local function usecase_actor_of(statement)
        local id, raw = statement:match("^actor%s+([A-Za-z0-9_.%-]+)%s+as%s+(.+)$")
        if id == nil then
            return statement:match("^actor%s+([A-Za-z0-9_.%-]+)$")
        end
        local text = plain_label(raw)
        if text == "" then
            return nil
        end
        return id .. "[" .. text .. "]"
    end

    -- The statements a usecase block reads, translated into the flowchart
    -- statements the engine draws. A `systemBoundary` opens a scope `end` closes,
    -- and a boundary the block leaves open throws, naming the header the block
    -- wrote and its line — the tree reader would otherwise name the `subgraph`
    -- this translation made of it.
    usecase_of = function(entries)
        local out = {}
        local open = {}
        for _, entry in ipairs(entries) do
            local statement = entry.statement
            local line = entry.line
            local boundary = usecase_boundary_of(statement)
            if boundary ~= nil then
                open[#open + 1] = entry
                out[#out + 1] = { line = line, statement = boundary }
            elseif statement == "end" and #open > 0 then
                open[#open] = nil
                out[#out + 1] = entry
            else
                local actor = usecase_actor_of(statement)
                if actor ~= nil then
                    out[#out + 1] = { line = line, statement = actor }
                else
                    out[#out + 1] = entry
                end
            end
        end
        if #open > 0 then
            local opener = open[#open]
            error(string.format(
                "  line %d: %s\n  why: systemBoundary never closed",
                opener.line, opener.statement
            ), 0)
        end
        return out
    end

    -- The engine shape each agentflow alias draws: the round, subroutine, leaning,
    -- curly, stadium and hexagon bracket forms the endpoint reader already draws.
    -- A `lin-doc` has no engine glyph, so `refdoc` takes the closest box the engine
    -- has.
    local AGENTFLOW_SHAPES = {
        task = { "(", ")" },
        tool = { "[[", "]]" },
        input = { "[/", "/]" },
        decision = { "{", "}" },
        refdoc = { "([", "])" },
        action = { "{{", "}}" },
    }

    -- The `subgraph` header a `flow` declaration opens: its id and the title its
    -- bracket names, the quotes stripped the way the tree reader strips them.
    -- `nil` answers a statement that opens no flow.
    local function agentflow_flow_of(statement)
        local id, title = statement:match("^flow%s+([A-Za-z0-9_.%-]+)%s*%[([^%]]*)%]$")
        if id == nil then
            id = statement:match("^flow%s+([A-Za-z0-9_.%-]+)$")
            title = ""
        end
        if id == nil then
            return nil
        end
        local shown = plain_label(title)
        if shown == "" then
            return "subgraph " .. id
        end
        return "subgraph " .. id .. "[" .. shown .. "]"
    end

    -- The engine node a statement carrying an `@{ shape: <alias> }` tail declares.
    -- `nil` answers a statement with no tail, which passes through unread. A tail
    -- the shape grammar does not name, a declaration the tail hangs off that names
    -- no node, and an alias outside the table all throw, naming the statement as
    -- written and its line.
    local function agentflow_node_of(statement, line, family)
        if not statement:find("@{", 1, true) then
            return nil
        end
        local head, alias = statement:match("^(.-)@{%s*shape:%s*([A-Za-z0-9%-]+)%s*%}$")
        local id, label = nil, ""
        if head ~= nil then
            local decl = trim(head)
            id, label = decl:match("^([A-Za-z0-9_.%-]+)%[([^%]]*)%]$")
            if id == nil then
                id = decl:match("^([A-Za-z0-9_.%-]+)$")
                label = ""
            end
        end
        if id == nil then
            error(string.format(
                "  line %d: %s\n  why: not a recognizable %s statement",
                line, statement, family
            ), 0)
        end
        local shape = AGENTFLOW_SHAPES[alias]
        if shape == nil then
            error(string.format(
                "  line %d: %s\n  why: unknown agentflow shape",
                line, statement
            ), 0)
        end
        local text = plain_label(label)
        if text == "" then
            text = id
        end
        return id .. shape[1] .. text .. shape[2]
    end

    -- The flowchart statements an agentflow block reads: every `flow` header its
    -- `subgraph`, every `@{ shape: ... }` node its engine bracket, and every other
    -- statement as the block wrote it. A `flow` the block leaves open throws,
    -- naming the header the block wrote and its line — the tree reader would
    -- otherwise name the `subgraph` this translation made of it.
    agentflow_of = function(entries, family)
        local out = {}
        local open = {}
        for _, entry in ipairs(entries) do
            local statement = entry.statement
            local line = entry.line
            local flow = agentflow_flow_of(statement)
            if flow ~= nil then
                open[#open + 1] = entry
                out[#out + 1] = { line = line, statement = flow }
            elseif statement == "end" and #open > 0 then
                open[#open] = nil
                out[#out + 1] = entry
            else
                local node = agentflow_node_of(statement, line, family)
                if node ~= nil then
                    out[#out + 1] = { line = line, statement = node }
                else
                    out[#out + 1] = entry
                end
            end
        end
        if #open > 0 then
            local opener = open[#open]
            error(string.format(
                "  line %d: %s\n  why: flow never closed",
                opener.line, opener.statement
            ), 0)
        end
        return out
    end

    -- One architecture declaration: the id, the label its bracket names and the
    -- group its `in` names, or `nil` for a statement that declares none. The icon
    -- between the id and the label drops; a malformed declaration answers `nil`.
    local function architecture_decl_of(statement, keyword)
        local id, rest = statement:match("^" .. keyword .. "%s+([A-Za-z0-9_.%-]+)(.*)$")
        if id == nil then
            return nil
        end
        local icon = rest:match("^%(%([^%)]*%)%)")
        if icon == nil then
            icon = rest:match("^%([^%)]*%)")
        end
        if icon ~= nil then
            rest = rest:sub(#icon + 1)
        end
        local label = ""
        if rest:sub(1, 1) == "[" then
            local held = rest:match("^%[([^%]]*)%]")
            if held == nil then
                return nil
            end
            label = held
            rest = rest:sub(#held + 3)
        end
        local group = ""
        if rest ~= "" then
            group = rest:match("^%s+in%s+([A-Za-z0-9_.%-]+)$") or ""
            if group == "" then
                return nil
            end
        end
        return { id = id, label = plain_label(label), group = group }
    end

    -- The container a `group` declaration opens: its id, the label its bracket
    -- names, the group it sits in, and the statement as written.
    local function architecture_group_of(statement, line)
        local decl = architecture_decl_of(statement, "group")
        if decl == nil then
            return nil
        end
        return {
            id = decl.id,
            label = decl.label,
            parent = decl.group,
            line = line,
            raw = statement,
        }
    end

    -- The node a `service` or `junction` declaration names: the id, the statement
    -- that draws it — the labelled square box a service carries, the bare box of a
    -- junction — and the group its `in` puts it in. `nil` answers a statement that
    -- declares neither.
    local function architecture_member_of(statement, line)
        local service = architecture_decl_of(statement, "service")
        if service ~= nil then
            local node = service.id
            if service.label ~= "" then
                node = service.id .. "[" .. service.label .. "]"
            end
            return {
                id = service.id,
                node = node,
                group = service.group,
                line = line,
                raw = statement,
            }
        end
        local id, group = statement:match("^junction%s+([A-Za-z0-9_.%-]+)%s+in%s+([A-Za-z0-9_.%-]+)$")
        if id == nil then
            id = statement:match("^junction%s+([A-Za-z0-9_.%-]+)$")
            group = ""
        end
        if id == nil then
            return nil
        end
        return { id = id, node = id, group = group, line = line, raw = statement }
    end

    -- The flowchart edge an architecture edge names: the two ids and the
    -- arrowheads the statement carries between its side letters. A bare `--` draws
    -- the flow's `---`, each arrow its own headed form, and a label mid-arrow the
    -- flowchart's `-- text -->` form. `nil` answers an arrow pair this renderer
    -- does not draw.
    local function architecture_edge_text(a, b, mid)
        if mid == "--" then
            return a .. " --- " .. b
        end
        if mid == "-->" then
            return a .. " --> " .. b
        end
        if mid == "<--" then
            return a .. " <-- " .. b
        end
        if mid == "<-->" then
            return a .. " <--> " .. b
        end
        local held = mid:match("^%-%-%s+([^%-]+)%s+%-%->$")
        if held == nil then
            return nil
        end
        local text = plain_label(held)
        if text == "" then
            return nil
        end
        return a .. " -- " .. text .. " --> " .. b
    end

    -- The edge a statement declares: its two ids either side of the side letters,
    -- the separator and its label between them, read into the flowchart edge the
    -- engine draws. `nil` answers a statement that declares no edge.
    local function architecture_edge_of(statement, line)
        local a, _, rest = statement:match("^([A-Za-z0-9_.%-]+):([LRTB])(.*)$")
        if a == nil then
            return nil
        end
        local mid, _, b = rest:match("^%s+(.-)%s+([LRTB]):([A-Za-z0-9_.%-]+)$")
        if mid == nil or mid == "" then
            return nil
        end
        local text = architecture_edge_text(a, b, trim(mid))
        if text == nil then
            return nil
        end
        return { line = line, statement = text }
    end

    -- Every group id that hangs off a root group, at any depth. A group none of
    -- them reaches sits in a parent cycle and so is never drawn.
    local function architecture_reachable(groups)
        local seen = {}
        for _, one in ipairs(groups) do
            if one.parent == "" then
                seen[#seen + 1] = one.id
            end
        end
        local grown = true
        while grown do
            grown = false
            for _, one in ipairs(groups) do
                if holds(seen, one.parent) and not holds(seen, one.id) then
                    seen[#seen + 1] = one.id
                    grown = true
                end
            end
        end
        return seen
    end

    -- One group's `subgraph` block: its header, then its own members and its child
    -- groups in the order the block declared them, then the `end` that closes it.
    local function architecture_group_block(group, groups, members, inside)
        local here = {}
        for _, id in ipairs(inside) do
            here[#here + 1] = id
        end
        here[#here + 1] = group.id
        local header = "subgraph " .. group.id
        if group.label ~= "" then
            header = "subgraph " .. group.id .. "[" .. group.label .. "]"
        end
        local parts = {}
        for _, one in ipairs(members) do
            if one.group == group.id then
                parts[#parts + 1] = {
                    line = one.line,
                    order = one.line,
                    seq = #parts + 1,
                    text = one.node,
                    block = nil,
                }
            end
        end
        local seq = #parts
        for _, one in ipairs(groups) do
            if one.parent == group.id and not holds(here, one.id) then
                seq = seq + 1
                parts[#parts + 1] = {
                    line = one.line,
                    order = one.line,
                    seq = seq,
                    text = "",
                    block = one,
                }
            end
        end
        table.sort(parts, function(left, right)
            if left.order == right.order then
                return left.seq < right.seq
            end
            return left.order < right.order
        end)
        local out = { { line = group.line, statement = header } }
        for _, part in ipairs(parts) do
            if part.block ~= nil then
                for _, one in ipairs(architecture_group_block(part.block, groups, members, here)) do
                    out[#out + 1] = one
                end
            else
                out[#out + 1] = { line = part.line, statement = part.text }
            end
        end
        out[#out + 1] = { line = group.line, statement = "end" }
        return out
    end

    -- The flowchart statements an architecture block reads: the declarations
    -- become the container tree their `in` clauses name, root members first, then
    -- every root group's block, then the edges. A statement the vocabulary does
    -- not name throws under the family the header declared, a member or group
    -- naming a group the block never declared throws naming that group, and a
    -- group declared twice throws.
    architecture_of = function(entries, family)
        local groups, members, edges = {}, {}, {}
        for _, entry in ipairs(entries) do
            local statement = entry.statement
            local line = entry.line
            local group = architecture_group_of(statement, line)
            if group ~= nil then
                for _, one in ipairs(groups) do
                    if one.id == group.id then
                        error(string.format(
                            "  line %d: %s\n  why: the group %s is declared twice",
                            line, statement, group.id
                        ), 0)
                    end
                end
                groups[#groups + 1] = group
            else
                local member = architecture_member_of(statement, line)
                local edge = nil
                if member == nil then
                    edge = architecture_edge_of(statement, line)
                end
                if member ~= nil then
                    members[#members + 1] = member
                elseif edge ~= nil then
                    edges[#edges + 1] = edge
                else
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable %s statement",
                        line, statement, family
                    ), 0)
                end
            end
        end
        local group_ids = {}
        for _, one in ipairs(groups) do
            group_ids[#group_ids + 1] = one.id
        end
        for _, one in ipairs(groups) do
            if one.parent ~= "" and not holds(group_ids, one.parent) then
                error(string.format(
                    "  line %d: %s\n  why: the group %s is not declared",
                    one.line, one.raw, one.parent
                ), 0)
            end
        end
        for _, one in ipairs(members) do
            if one.group ~= "" and not holds(group_ids, one.group) then
                error(string.format(
                    "  line %d: %s\n  why: the group %s is not declared",
                    one.line, one.raw, one.group
                ), 0)
            end
        end
        local reachable = architecture_reachable(groups)
        for _, one in ipairs(groups) do
            if not holds(reachable, one.id) then
                error(string.format(
                    "  line %d: %s\n  why: the group %s is nested inside itself",
                    one.line, one.raw, one.id
                ), 0)
            end
        end
        local out = {}
        for _, one in ipairs(members) do
            if one.group == "" then
                out[#out + 1] = { line = one.line, statement = one.node }
            end
        end
        for _, one in ipairs(groups) do
            if one.parent == "" then
                for _, part in ipairs(architecture_group_block(one, groups, members, {})) do
                    out[#out + 1] = part
                end
            end
        end
        for _, one in ipairs(edges) do
            out[#out + 1] = one
        end
        return out
    end
end

-- ─── the flowchart parse ────────────────────────────────────────────────────

-- The statements of a block: one per line, each line split on `;`, trimmed, the
-- empty ones and the `%%` comment lines dropped. Each statement carries the
-- 1-based physical source line it was written on: a `;` writes two statements on
-- one line, so a reject names that line rather than the statement's index. A
-- leading frontmatter block is dropped first, and the lines it took still count.
local function statements_of(content)
    local body = strip_frontmatter(content)
    local dropped = #lines_of(content) - #lines_of(body)
    local out = {}
    for index, line in ipairs(lines_of(body)) do
        for _, part in ipairs(split_row(line, ";")) do
            local statement = trim(part)
            if statement ~= "" and statement:sub(1, 2) ~= "%%" then
                out[#out + 1] = { line = index + dropped, statement = statement }
            end
        end
    end
    return out
end

-- The graph a flowchart-family block declares: its direction, its nodes in
-- first-seen order, their labels, its edges, and (for a block carrying
-- containers) its nested container records. A block this renderer does not
-- accept throws, carrying the statement it rejected and that statement's number.
local function parse_flowchart(content)
    local statements = statements_of(content)
    if #statements == 0 then
        error("  line 1\n  why: empty source", 0)
    end
    local header = statements[1].statement
    local header_line = statements[1].line
    local words = split_row((header:gsub("%s+", " ")), " ")
    local family = words[1]
    local state = family == "stateDiagram" or family == "stateDiagram-v2"
    local usecase = family == "usecase"
    local architecture = family == "architecture" or family == "architecture-beta"
    local agentflow = family == "agentflow" or family == "agentflow-beta"
    local known = state
        or family == "graph"
        or family == "flowchart"
        or family == "swimlane"
        or usecase
        or architecture
        or agentflow
    if not known then
        error(string.format("  line %d: %s\n  why: unknown family", header_line, family), 0)
    end
    local written = "TB"
    if not state and not architecture and #words > 1 then
        written = words[2]:upper()
    end
    local dir = written
    if written == "TD" then
        dir = "TB"
    end
    if not holds(FLOW_DIRECTIONS, dir) then
        error(string.format(
            "  line %d: %s\n  why: unknown direction %s",
            header_line, header, written
        ), 0)
    end
    if architecture and #words > 1 then
        error(string.format(
            "  line %d: %s\n  why: unknown direction %s",
            header_line, header, words[2]:upper()
        ), 0)
    end
    local rest = {}
    for index = 2, #statements do
        rest[#rest + 1] = statements[index]
    end
    if usecase then
        rest = usecase_of(rest)
    elseif architecture then
        rest = architecture_of(rest, family)
    elseif agentflow then
        rest = agentflow_of(rest, family)
    end
    if state then
        -- A composite `state <id> { ... }` scope pairs its braces the way a
        -- container pairs its `end`, and its members draw through the same wall
        -- boxes: the tree reader, the id rules and the cluster pass are shared.
        local tree = flow_tree_of(true, rest)
        local owners = flow_owners_of(true, tree)
        local built = flow_group_of(true, family, dir, tree, false, "", owners, {}, header_line)
        if #built.nodes == 0 then
            error(string.format(
                "  line %d: %s\n  why: no states declared",
                header_line, header
            ), 0)
        end
        return flow_noted({
            dir = dir,
            state = true,
            nodes = built.nodes,
            edges = built.edges,
            clusters = built.clusters,
        }, built.notes or {})
    end
    -- A container line opens a scope `end` closes; the tree reader nests them to
    -- any depth and rejects the block on any malformed pairing, an unknown
    -- `direction` argument, a `direction` line outside a container, a duplicate
    -- container id, or a container id that is also declared a member.
    local tree = flow_tree_of(false, rest)
    if #tree.children > 0 then
        local owners = flow_owners_of(false, tree)
        local built = flow_group_of(false, family, dir, tree, false, "", owners, {}, header_line)
        return {
            dir = dir,
            state = false,
            nodes = built.nodes,
            edges = built.edges,
            clusters = built.clusters,
        }
    end
    local plain = flow_graph_of(false, family, "", tree.own)
    if #plain.nodes == 0 then
        error(string.format("  line %d: %s\n  why: no nodes declared", header_line, header), 0)
    end
    local labelled = flow_labelled(false, plain.nodes, plain.named, plain.shaped, plain.barred)
    return { dir = dir, state = false, nodes = labelled, edges = plain.edges }
end

-- ─── draw ───────────────────────────────────────────────────────────────────

-- The narrowest box body: a one-cell label still reads as a box, not a stub.
local FLOW_BODY_MIN = 3

-- The cells two boxes in a layer keep between them, and the room two columns of a
-- horizontal layout leave by default: the width ladder lowers that floor and a
-- label crossing the gutter may widen it.
local FLOW_GUTTER = 2

-- The cells a bar spans: a state diagram's `<<fork>>` and `<<join>>` annotations
-- draw one row of this width where a box would stand.
local FLOW_BAR_SPAN = 5

-- A blank grid: one row per line, one cell per character column.
local function grid_new(height, width)
    local grid = {}
    for row = 0, height - 1 do
        local cells = {}
        for column = 0, width - 1 do
            cells[column + 1] = " "
        end
        grid[row + 1] = cells
    end
    return grid
end

-- One cell of the grid, at (x, y). A cell past the grid is the crash the Nushell
-- layout takes there too, never a silent widening of the card.
local function grid_put(grid, x, y, ch)
    local row = grid[y + 1]
    if row == nil or x < 0 or x > #row - 1 then
        error(string.format("grid cell out of range: x=%d y=%d", x, y), 0)
    end
    row[x + 1] = ch
    return grid
end

-- A grid's rows and cells, copied: a walk that reads the picture as the boxes and
-- the arrows left it reads a copy, so the rails it draws never move the picture
-- under its own feet.
local function grid_copy(grid)
    local out = {}
    for row_index, row in ipairs(grid) do
        local cells = {}
        for cell_index, cell in ipairs(row) do
            cells[cell_index] = cell
        end
        out[row_index] = cells
    end
    return out
end

-- The cell at (x, y), or `blank` where the grid holds nothing there.
local function grid_at(grid, x, y, blank)
    local row = grid[y + 1]
    if row == nil then
        return blank
    end
    local held = row[x + 1]
    if held == nil then
        return blank
    end
    return held
end

-- A cell of a connector row: the four arms an edge may leave it by, and the style
-- the arms holding it carry. A cell no solid arm touches draws its straight run
-- dashed, a cell any thick arm touches draws the double-line family, and a cell
-- both a thick and a solid arm touch draws thick: thick outranks solid, which
-- outranks dashed.
local function flow_arms_new(size)
    local arms = {}
    for at = 0, size - 1 do
        arms[at + 1] = { l = false, r = false, u = false, d = false, solid = false, thick = false }
    end
    return arms
end

local function flow_arms_set(arms, at, arm, dashed, thick)
    local cell = arms[at + 1]
    if cell == nil then
        error(string.format("connector cell out of range: %d", at), 0)
    end
    cell[arm] = true
    cell.solid = cell.solid or (not dashed)
    cell.thick = cell.thick or (thick == true)
end

-- The line glyph carrying exactly the given arms. `""` answers a cell no edge
-- touches, so an untouched cell keeps its blank.
local function flow_join(cell)
    local l, r, u, d = cell.l, cell.r, cell.u, cell.d
    if l and r then
        if u and d then
            return "┼"
        elseif u then
            return "┴"
        elseif d then
            return "┬"
        end
        return "─"
    elseif l then
        if u and d then
            return "┤"
        elseif u then
            return "┘"
        elseif d then
            return "┐"
        end
        return "─"
    elseif r then
        if u and d then
            return "├"
        elseif u then
            return "└"
        elseif d then
            return "┌"
        end
        return "─"
    elseif u or d then
        return "│"
    end
    return ""
end

-- The double-line form of a glyph: the thick-link family, which maps one-to-one
-- onto the glyphs `flow_join` answers with. A glyph with no double form answers
-- itself.
local FLOW_THICK_GLYPHS = {
    ["─"] = "═",
    ["│"] = "║",
    ["┌"] = "╔",
    ["┐"] = "╗",
    ["└"] = "╚",
    ["┘"] = "╝",
    ["├"] = "╠",
    ["┤"] = "╣",
    ["┬"] = "╦",
    ["┴"] = "╩",
    ["┼"] = "╬",
}

local function flow_thick(ch)
    return FLOW_THICK_GLYPHS[ch] or ch
end

-- The dashed form of a straight run glyph: `┄` across and `┆` down. A corner or a
-- junction has no dashed form — box drawing has no dashed elbow — so it answers
-- the glyph it was given and stays solid.
local FLOW_DASH_GLYPHS = {
    ["─"] = "┄",
    ["│"] = "┆",
}

local function flow_dash(ch)
    return FLOW_DASH_GLYPHS[ch] or ch
end

-- The double-line glyphs, as the list the ink rank holds.
local FLOW_THICK_LIST = {}
for _, glyph in pairs(FLOW_THICK_GLYPHS) do
    FLOW_THICK_LIST[#FLOW_THICK_LIST + 1] = glyph
end

-- The precedence a drawn cell carries: the double-line family outranks a plain
-- line, which outranks a dashed one, and a cell holding no line ranks lowest, so
-- any ink paints it.
local function flow_ink_rank(ch)
    if ch == " " then
        return 0
    end
    if ch == "┄" or ch == "┆" then
        return 1
    end
    if holds(FLOW_THICK_LIST, ch) then
        return 3
    end
    return 2
end

-- The glyph a connector cell draws: its arms joined, in the style the arms hold —
-- the double-line family when any thick arm touches the cell, the dashed form when
-- no solid arm does, and the plain glyph otherwise.
local function flow_styled(cell)
    local glyph = flow_join(cell)
    if cell.thick then
        return flow_thick(glyph)
    end
    if cell.solid == nil or cell.solid then
        return glyph
    end
    return flow_dash(glyph)
end

-- The glyph one end of an edge draws: a circle end names `o`, a cross end `x`, a
-- triangle `△`, a filled diamond `◆` and an open one `◇`. A bar and a crow's foot
-- span the run, so their cell reads the axis the arrowhead names: the bar draws
-- `━` across a vertical run and `┃` across a horizontal one, and the foot — a
-- one-cell stand-in for mermaid's three-prong fan — draws `⌄` on a vertical run
-- and `<` on a horizontal one. An end naming no glyph (`none`) answers the empty
-- string — the run's own line reaches the box wall in its place.
local function flow_end_glyph(kind, arrow)
    local upright = arrow == "▼" or arrow == "▲"
    if kind == "none" then
        return ""
    end
    if kind == "circle" then
        return "o"
    end
    if kind == "cross" then
        return "x"
    end
    if kind == "triangle-open" then
        return "△"
    end
    if kind == "diamond-fill" then
        return "◆"
    end
    if kind == "diamond-open" then
        return "◇"
    end
    if kind == "bar" or kind == "bar-bar" or kind == "bar-circle" then
        return upright and "━" or "┃"
    end
    if kind == "foot" or kind == "foot-circle" or kind == "foot-bar" then
        return upright and "⌄" or "<"
    end
    return arrow
end

-- The tail cell of a composed end: the second glyph of the pair, which stands one
-- cell back along the run from the head the box wall carries.
local function flow_end_tail(kind, arrow)
    local upright = arrow == "▼" or arrow == "▲"
    if kind == "bar-bar" or kind == "foot-bar" then
        return upright and "━" or "┃"
    end
    if kind == "bar-circle" or kind == "foot-circle" then
        return "o"
    end
    return ""
end

-- The same cell, seen in the mirror. A layout that flows left to right answers a
-- right-to-left one by flipping where each glyph lands, not by flipping the text.
local FLOW_HFLIP = {
    ["┌"] = "┐", ["┐"] = "┌", ["└"] = "┘", ["┘"] = "└",
    ["╭"] = "╮", ["╮"] = "╭", ["╰"] = "╯", ["╯"] = "╰",
    ["╱"] = "╲", ["╲"] = "╱",
    ["├"] = "┤", ["┤"] = "├",
    ["╔"] = "╗", ["╗"] = "╔", ["╚"] = "╝", ["╝"] = "╚",
    ["╠"] = "╣", ["╣"] = "╠",
    ["▶"] = "◀", ["◀"] = "▶",
    ["<"] = ">", [">"] = "<",
}

local function flow_hflip(ch)
    return FLOW_HFLIP[ch] or ch
end

-- The same cell, seen from below: what turns a top-to-bottom layout into the
-- bottom-to-top one. A curved corner turns with the rest, and the bar junctions
-- swap ends.
local FLOW_VFLIP = {
    ["┌"] = "└", ["└"] = "┌", ["┐"] = "┘", ["┘"] = "┐",
    ["╭"] = "╰", ["╰"] = "╭", ["╮"] = "╯", ["╯"] = "╮",
    ["╱"] = "╲", ["╲"] = "╱",
    ["╔"] = "╚", ["╚"] = "╔", ["╗"] = "╝", ["╝"] = "╗",
    ["▼"] = "▲", ["▲"] = "▼",
    ["⌄"] = "⌃", ["⌃"] = "⌄",
    ["┬"] = "┴", ["┴"] = "┬",
    ["╦"] = "╩", ["╩"] = "╦",
}

local function flow_vflip(ch)
    return FLOW_VFLIP[ch] or ch
end

-- One cell of a horizontal layout, placed and oriented for the direction.
local function flow_put(grid, x, y, ch, flip, full)
    local at = x
    local glyph = ch
    if flip then
        at = full - 1 - x
        glyph = flow_hflip(ch)
    end
    return grid_put(grid, at, y, glyph)
end

-- One cell of a straight run, placed and oriented for the direction: the styled
-- glyph for a dotted or a thick edge, laid over the cell by the shared-cell rule.
-- The run resolves by family, never by the order its edges arrive: an incoming
-- thick edge paints over a plain or a dashed run, a plain edge paints over a
-- dashed one, and no edge paints over a cell the double-line family already
-- holds.
local function flow_run_put(grid, x, y, ch, dashed, flip, full, thick)
    local ink = ch
    if thick then
        ink = flow_thick(ch)
    elseif dashed then
        ink = flow_dash(ch)
    end
    local at = x
    if flip then
        at = full - 1 - x
    end
    local held = grid_at(grid, at, y, " ")
    if flow_ink_rank(held) > flow_ink_rank(ink) then
        return grid
    end
    return flow_put(grid, x, y, ink, flip, full)
end

-- The joint a connector carves in its source's bottom border: `┬` for a line that
-- stays single, `╦` for a thick one. A cell an earlier edge already carved keeps
-- the family it holds, so a solid edge arriving later never downgrades a thick
-- joint.
local function flow_carve_put(grid, x, y, thick)
    local held = grid_at(grid, x, y, " ")
    if held == "╦" then
        return grid
    end
    if thick then
        return grid_put(grid, x, y, "╦")
    end
    return grid_put(grid, x, y, "┬")
end

-- A run of readable text, mirrored in place rather than reversed, so a box label
-- stays a label in a mirrored layout.
local function flow_text(grid, text, x, y, flip, full)
    local span = cell_length(text)
    local start = x
    if flip then
        start = full - x - span
    end
    local out = grid
    for index = 0, span - 1 do
        local cell = cell_slice(text, index + 1, index + 1)
        out = grid_put(out, start + index, y, cell)
    end
    return out
end

-- The arms a rail's cell carries, laid over whatever an earlier rail reserved
-- there: two rails meeting in one cell draw one junction, instead of the later
-- erasing the earlier and leaving a line that ends nowhere. A cell a solid rail
-- holds stays solid for every rail that meets it there, and a cell a thick rail
-- holds draws the double-line family.
local function rail_own(owned, at, row, l, r, u, d, dashed, thick)
    for _, cell in ipairs(owned) do
        if cell.at == at and cell.row == row then
            cell.l = cell.l or l
            cell.r = cell.r or r
            cell.u = cell.u or u
            cell.d = cell.d or d
            cell.solid = cell.solid or (not dashed)
            cell.thick = cell.thick or (thick == true)
            return owned
        end
    end
    owned[#owned + 1] = {
        at = at,
        row = row,
        l = l,
        r = r,
        u = u,
        d = d,
        solid = not dashed,
        thick = thick == true,
    }
    return owned
end

-- The glyph the arms reserved at a cell draw: every arm recorded there, joined,
-- in the style the rails holding the cell give it.
local function rail_glyph(owned, at, row)
    for _, cell in ipairs(owned) do
        if cell.at == at and cell.row == row then
            return flow_styled(cell)
        end
    end
    return ""
end

-- One end of an edge put into the grid: the head glyph at (x, y) and the tail
-- cell one step along the run where the end is a composed pair. An end naming no
-- glyph draws the run's own line there, in its style.
local function flow_end_put(grid, x, y, kind, arrow, dx, dy, flip, full, dashed, thick)
    local glyph = flow_end_glyph(kind, arrow)
    if glyph == "" then
        local run = "─"
        if arrow == "▼" or arrow == "▲" then
            run = "│"
        end
        return flow_run_put(grid, x, y, run, dashed, flip, full, thick)
    end
    local out = flow_put(grid, x, y, glyph, flip, full)
    local tail = flow_end_tail(kind, arrow)
    if tail == "" then
        return out
    end
    return flow_put(out, x + dx, y + dy, tail, flip, full)
end

-- The depth the walkers keep between two bands: the gutter a caller asks for,
-- never shallower than the landed `FLOW_GUTTER` two cells.
local function flow_channel_depth(gutter)
    if gutter > FLOW_GUTTER then
        return gutter
    end
    return FLOW_GUTTER
end

-- The run down a channel past the elbow row to the head row, a cell in each
-- arrow's own style. At the landed depth of two the two rows stand together and
-- nothing is put.
local function flow_channel_run(grid, arrows, elbow, head_row, full)
    local out = grid
    for _, arrow in ipairs(arrows) do
        for row = elbow + 1, head_row - 1 do
            out = flow_run_put(out, arrow.at, row, "│", arrow.dashed, false, full, arrow.thick)
        end
    end
    return out
end

-- The cell a box's arrows leave from: the middle of its width.
local function flow_center(left, span)
    return left + math.floor((span - 1) / 2)
end

-- The border glyphs a node's shape draws: its four corners, the bar it stands
-- inside each wall, and the point it carries in a wall. Every other shape — the
-- square, the round and the curly brackets, and a node no bracket shaped — draws
-- the square box the family has always drawn.
local FLOW_SHAPES = {
    stadium = { top_left = "╭", top_right = "╮", bottom_left = "╰", bottom_right = "╯" },
    cylinder = { top_left = "╭", top_right = "╮", bottom_left = "└", bottom_right = "┘" },
    subroutine = { top_left = "┌", top_right = "┐", bottom_left = "└", bottom_right = "┘", bar = "│" },
    hexagon = { top_left = "╱", top_right = "╲", bottom_left = "╲", bottom_right = "╱" },
    ["parallelogram-r"] = { top_left = "╱", top_right = "╱", bottom_left = "╱", bottom_right = "╱" },
    ["parallelogram-l"] = { top_left = "╲", top_right = "╲", bottom_left = "╲", bottom_right = "╲" },
    ["trapezoid-l"] = { top_left = "╱", top_right = "╲", bottom_left = "╰", bottom_right = "╯" },
    ["trapezoid-r"] = { top_left = "╭", top_right = "╮", bottom_left = "╲", bottom_right = "╱" },
    asym = { top_left = "┌", top_right = "┐", bottom_left = "└", bottom_right = "┘", point = "▶" },
}

local FLOW_SHAPE_SQUARE = { top_left = "┌", top_right = "┐", bottom_left = "└", bottom_right = "┘" }

local function flow_shape_glyphs(shape)
    local held = FLOW_SHAPES[shape] or FLOW_SHAPE_SQUARE
    return {
        top_left = held.top_left,
        top_right = held.top_right,
        bottom_left = held.bottom_left,
        bottom_right = held.bottom_right,
        bar = held.bar or "",
        point = held.point or "",
    }
end

-- The cells a shape spends past its label and the two walls: a subroutine stands a
-- bar inside each wall and an asymmetric box carries a point of its own, so each
-- of them is two cells wider than a shape that carries the label alone.
local function flow_shape_extra(shape)
    if shape == "subroutine" or shape == "asym" then
        return 2
    end
    return 0
end

-- One bar: the single double-line run a `<<fork>>` or `<<join>>` annotation draws
-- in place of a box. The row carries no text: a transition meets the run itself,
-- so the layout writes the junction where the line leaves or lands.
local function flow_bar(grid, left, top, span, flip, full)
    local out = grid
    for at = 0, span - 1 do
        out = flow_put(out, left + at, top, "═", flip, full)
    end
    return out
end

-- One box: a top border, the label row, and a bottom border, drawn in the glyph
-- family its shape names. A subroutine stands a bar one cell inside each wall,
-- joined to the borders above and below it, and its label starts one cell further
-- in than the other shapes' does. An asymmetric box carries its shape's point in
-- the label row, one cell inside the right wall.
local function flow_box(grid, left, top, span, label, shape, flip, full)
    local glyphs = flow_shape_glyphs(shape)
    local bar = glyphs.bar
    local last = left + span - 1
    local out = grid
    for at = 1, span - 2 do
        out = flow_put(out, left + at, top, "─", flip, full)
        out = flow_put(out, left + at, top + 2, "─", flip, full)
    end
    out = flow_put(out, left, top, glyphs.top_left, flip, full)
    out = flow_put(out, last, top, glyphs.top_right, flip, full)
    out = flow_put(out, left, top + 1, "│", flip, full)
    out = flow_put(out, last, top + 1, "│", flip, full)
    out = flow_put(out, left, top + 2, glyphs.bottom_left, flip, full)
    out = flow_put(out, last, top + 2, glyphs.bottom_right, flip, full)
    if bar ~= "" then
        for _, at in ipairs({ left + 1, last - 1 }) do
            out = flow_put(out, at, top, "┬", flip, full)
            out = flow_put(out, at, top + 1, bar, flip, full)
            out = flow_put(out, at, top + 2, "┴", flip, full)
        end
    end
    if glyphs.point ~= "" then
        out = flow_put(out, last - 2, top + 1, glyphs.point, flip, full)
    end
    local label_at = left + 2
    if bar ~= "" then
        label_at = left + 3
    end
    return flow_text(out, label, label_at, top + 1, flip, full)
end

-- One box that carries member rows: the title row, then a row per member between
-- the walls, and the bottom border past the last of them. A `text` row draws its
-- text centred between the walls, cut with `…` to what the box holds; a `rule` row
-- draws a full-width divider.
local function flow_rows_box(grid, left, top, span, title, rows, flip, full)
    local glyphs = flow_shape_glyphs("square")
    local last = left + span - 1
    local bottom = top + 2 + #rows
    local budget = math.max(span - 4, 1)
    local out = grid
    for at = 1, span - 2 do
        out = flow_put(out, left + at, top, "─", flip, full)
        out = flow_put(out, left + at, bottom, "─", flip, full)
    end
    for at = 1, bottom - top - 1 do
        out = flow_put(out, left, top + at, "│", flip, full)
        out = flow_put(out, last, top + at, "│", flip, full)
    end
    out = flow_put(out, left, top, glyphs.top_left, flip, full)
    out = flow_put(out, last, top, glyphs.top_right, flip, full)
    out = flow_put(out, left, bottom, glyphs.bottom_left, flip, full)
    out = flow_put(out, last, bottom, glyphs.bottom_right, flip, full)
    local cut_title = label_cut(title, budget)
    out = flow_text(out, cut_title, left + 2, top + 1, flip, full)
    local at = top + 1
    for _, row in ipairs(rows) do
        at = at + 1
        local text = label_cut(row.text or "", budget)
        if (row.kind or "text") == "rule" then
            for cell = left + 1, last - 1 do
                out = flow_put(out, cell, at, "─", flip, full)
            end
            out = flow_put(out, left, at, "├", flip, full)
            out = flow_put(out, last, at, "┤", flip, full)
        end
        if text ~= "" then
            local room = math.max(span - 2 - cell_length(text), 0)
            out = flow_text(out, text, left + 1 + math.floor(room / 2), at, flip, full)
        end
    end
    return out
end

-- The box one plain node draws: the three-row box for a node that carries no
-- member rows, and the rows box for one that does.
local function flow_node_box(grid, left, top, span, label, shape, rows, flip, full)
    if #rows == 0 then
        return flow_box(grid, left, top, span, label, shape, flip, full)
    end
    return flow_rows_box(grid, left, top, span, label, rows, flip, full)
end

-- The width and height of one plain node's box: three rows for a node that
-- carries no member rows, and a row per member past the title row for one that
-- does. The box is as wide as its longest of title and member rows, never
-- narrower than the narrowest box body.
local function flow_node_size(label, shape, rows)
    local extra = flow_shape_extra(shape)
    local longest = cell_length(label)
    for _, row in ipairs(rows) do
        local wide = cell_length(row.text or "")
        if wide > longest then
            longest = wide
        end
    end
    local span = longest + 2 + extra
    local body = span
    if span <= FLOW_BODY_MIN then
        body = FLOW_BODY_MIN
    end
    local tall = 3
    if #rows > 0 then
        tall = 3 + #rows
    end
    return { wide = body + 2, tall = tall }
end

-- ─── layout ─────────────────────────────────────────────────────────────────

-- The layer of every node: the longest path into it from a root. A back edge is
-- found by depth-first colouring and dropped before the walk, so a cycle layers
-- like the chain it contains instead of growing without bound.
local function flow_layers(names, edges)
    local succ = {}
    local known = {}
    for _, name in ipairs(names) do
        succ[name] = {}
        known[name] = true
    end
    local pairs_of = {}
    for _, edge in ipairs(edges) do
        if known[edge.from] and known[edge.to] then
            local at = #pairs_of
            local steps = succ[edge.from]
            steps[#steps + 1] = { to = edge.to, at = at }
            pairs_of[#pairs_of + 1] = { from = edge.from, to = edge.to }
        end
    end

    -- Depth-first colouring: an edge into a grey node closes a cycle.
    local color = {}
    for _, name in ipairs(names) do
        color[name] = 0
    end
    local back = {}
    for _, start in ipairs(names) do
        if color[start] == 0 then
            color[start] = 1
            local stack = { start }
            while #stack > 0 do
                local here = stack[#stack]
                local steps = succ[here] or {}
                local pick = -1
                for index = 1, #steps do
                    if pick < 0 and color[steps[index].to] == 0 then
                        pick = index
                    end
                end
                if pick >= 0 then
                    local next_name = steps[pick].to
                    color[next_name] = 1
                    stack[#stack + 1] = next_name
                else
                    for _, step in ipairs(steps) do
                        if color[step.to] == 1 then
                            back[step.at] = true
                        end
                    end
                    color[here] = 2
                    table.remove(stack)
                end
            end
        end
    end

    -- The remaining graph is acyclic: walk it in rank order and relax.
    local indeg = {}
    for _, name in ipairs(names) do
        indeg[name] = 0
    end
    local forward = {}
    for at = 0, #pairs_of - 1 do
        if not back[at] then
            local pair = pairs_of[at + 1]
            forward[#forward + 1] = pair
            indeg[pair.to] = indeg[pair.to] + 1
        end
    end
    local layer = {}
    for _, name in ipairs(names) do
        layer[name] = 0
    end
    local queue = {}
    for _, name in ipairs(names) do
        if indeg[name] == 0 then
            queue[#queue + 1] = name
        end
    end
    local head = 1
    while head <= #queue do
        local here = queue[head]
        head = head + 1
        for _, pair in ipairs(forward) do
            if pair.from == here then
                local to = pair.to
                local depth = layer[here] + 1
                if depth > layer[to] then
                    layer[to] = depth
                end
                local left = indeg[to] - 1
                indeg[to] = left
                if left == 0 then
                    queue[#queue + 1] = to
                end
            end
        end
    end
    return layer
end

-- The nodes of each layer, in the order the block first named them.
local function flow_columns(names, layer)
    local deepest = 0
    for _, name in ipairs(names) do
        if layer[name] > deepest then
            deepest = layer[name]
        end
    end
    local bands = {}
    for at = 0, deepest do
        local band = {}
        for _, name in ipairs(names) do
            if layer[name] == at then
                band[#band + 1] = name
            end
        end
        bands[#bands + 1] = band
    end
    return bands
end

-- ─── rows, left to right ────────────────────────────────────────────────────

-- The row a gutter label takes: the row above the row its arrowhead lands in, the
-- nearest free row above or below that when another label or a head row holds it,
-- and the first row past the picture when the boxes have none left.
local function label_row(prefer, filled, tall, past)
    if not holds(filled, prefer) then
        return prefer
    end
    local row = prefer - 1
    while row >= 0 do
        if not holds(filled, row) then
            return row
        end
        row = row - 1
    end
    row = prefer + 1
    while row < tall do
        if not holds(filled, row) then
            return row
        end
        row = row + 1
    end
    return past
end

-- One gutter's label rows, in edge order: `rows` answers -1 for an edge that
-- carries no label. Every crossing edge lands a head on its target's row, so all
-- of those rows are held before the first label is placed. A gutter whose labels
-- outnumber the rows the boxes leave free answers rows past `floor`, and `grow`
-- is how many the card has to grow to hold them.
local function gutter_label_rows(edges, layer, mid_of, index, tall, floor)
    local count = #edges
    local filled, wants = {}, {}
    for at = 0, count - 1 do
        local edge = edges[at + 1]
        if layer[edge.from] == index and layer[edge.to] == index + 1 then
            local stop = mid_of[edge.to]
            filled[#filled + 1] = stop
            if edge.label ~= "" then
                wants[#wants + 1] = { at = at, prefer = stop - 1 }
            end
        end
    end
    local rows = {}
    for at = 0, count - 1 do
        rows[at + 1] = -1
    end
    local past = floor
    for _, want in ipairs(wants) do
        local row = label_row(want.prefer, filled, tall, past)
        filled[#filled + 1] = row
        rows[want.at + 1] = row
        if row >= past then
            past = row + 1
        end
    end
    return { rows = rows, grow = past - floor }
end

-- A rail's dash run from `from` up to `to` on `row`: every cell joins the
-- reservation and draws the arms both rails there hold, so a run crossing an
-- earlier rail's vertical reads as one junction.
local function rail_run_lr(grid, owned, from, to, row, flip, full, dashed, thick)
    local out = grid
    local cells = owned
    for at = from, to - 1 do
        cells = rail_own(cells, at, row, true, true, false, false, dashed, thick)
        out = flow_put(out, at, row, rail_glyph(cells, at, row), flip, full)
    end
    return { grid = out, owned = cells }
end

-- One container's slot in a horizontal layout: the titled top wall, the card its
-- members drew between the walls, and the bottom wall. The corners are placed
-- through the mirror, so a right-to-left card draws the slot the other way round,
-- and the card's own lines keep their reading order.
local function flow_container_slot(grid, left, top, span, title, card, flip, full)
    local last = left + span - 1
    local bottom = top + #card + 1
    local out = grid
    for at = 1, span - 2 do
        out = flow_put(out, left + at, top, "─", flip, full)
        out = flow_put(out, left + at, bottom, "─", flip, full)
    end
    out = flow_put(out, left, top, "┌", flip, full)
    out = flow_put(out, last, top, "┐", flip, full)
    out = flow_put(out, left, bottom, "└", flip, full)
    out = flow_put(out, last, bottom, "┘", flip, full)
    out = flow_text(out, "─ " .. title .. " ", left + 1, top, flip, full)
    for _, row in ipairs(nu_range(top + 1, bottom)) do
        out = flow_put(out, left, row, "│", flip, full)
        out = flow_put(out, last, row, "│", flip, full)
    end
    local row = top + 1
    for _, line in ipairs(card) do
        out = flow_text(out, line, left + 2, row, flip, full)
        row = row + 1
    end
    return out
end

-- Whether an edge names a container. A container is a wall box to the rails: a
-- rank-skip edge that touches one is a wall connection, never a run.
local function wall_edge(cluster_of, edge)
    return cluster_of[edge.from] ~= nil or cluster_of[edge.to] ~= nil
end

-- The card's lines for a horizontal flow. Layers become columns; the gutter
-- between two columns holds the arrows that cross it, and an edge that skips a
-- column is carried below the boxes on a rail of its own. A container rides its
-- column as one slot of its own.
local function flow_rows_lr(graph, flip, gutter)
    local nodes = graph.nodes
    local edges = graph.edges
    local names = {}
    for _, node in ipairs(nodes) do
        names[#names + 1] = node.name
    end
    local layer = flow_layers(names, edges)
    local bands = flow_columns(names, layer)
    local many = #bands
    local label_of, shape_of = {}, {}
    for _, node in ipairs(nodes) do
        label_of[node.name] = node.label
        shape_of[node.name] = node.shape or ""
    end
    local clusters = graph.clusters or {}
    local cluster_of = {}
    for _, cluster in ipairs(clusters) do
        cluster_of[cluster.id] = cluster
    end

    -- A box is its label plus a cell of padding either side, and no narrower than
    -- the family's floor. A container is one slot of the column: the card its
    -- members drew between two walls, or the title wall alone when it holds none.
    local span_of, height_of = {}, {}
    for _, node in ipairs(nodes) do
        local name = node.name
        local cluster = cluster_of[name]
        if cluster ~= nil then
            local card = cluster.card or {}
            local inner = 0
            for _, line in ipairs(card) do
                local wide = cell_length(line)
                if wide > inner then
                    inner = wide
                end
            end
            local title = cluster.title or name
            span_of[name] = math.max(inner + 4, cell_length(title) + 6)
            height_of[name] = #card + 2
        else
            local extra = flow_shape_extra(shape_of[name])
            local span = cell_length(label_of[name]) + 2 + extra
            local body = span
            if span <= FLOW_BODY_MIN then
                body = FLOW_BODY_MIN
            end
            span_of[name] = body + 2
            height_of[name] = 3
        end
    end

    -- A column is as wide as its widest box and as tall as its stack of boxes, one
    -- blank row between two of them; the columns hang from the same top so the
    -- arrows between them stay level.
    local widths, heights, offset_of = {}, {}, {}
    for index = 0, many - 1 do
        local band = bands[index + 1]
        local widest = 0
        local at = 0
        for slot = 1, #band do
            local name = band[slot]
            local span = span_of[name]
            if span > widest then
                widest = span
            end
            if slot > 1 then
                at = at + height_of[band[slot - 1]] + 1
            end
            offset_of[name] = at
        end
        widths[index + 1] = widest
        local last_height = 0
        if band[#band] ~= nil then
            last_height = height_of[band[#band]]
        end
        heights[index + 1] = at + last_height
    end
    local tall = largest(heights)
    local top_of, mid_of = {}, {}
    for index = 0, many - 1 do
        local band = bands[index + 1]
        local hang = math.floor((tall - heights[index + 1]) / 2)
        for _, name in ipairs(band) do
            local top = hang + offset_of[name]
            local center = math.floor(height_of[name] / 2)
            top_of[name] = top
            mid_of[name] = top + center
        end
    end

    -- An edge label sits above its arrow, so its gutter is as wide as the longest
    -- label crossing it plus a cell either side. One cell always stays between two
    -- boxes whose arrows turn, though: an elbow needs a column to stand in.
    local gutters = {}
    for index = 0, many - 2 do
        local widest = gutter
        for _, edge in ipairs(edges) do
            if layer[edge.from] == index and layer[edge.to] == index + 1 then
                if edge.label ~= "" then
                    local span = cell_length(edge.label) + 2
                    if span > widest then
                        widest = span
                    end
                end
                if mid_of[edge.from] ~= mid_of[edge.to] and widest < 1 then
                    widest = 1
                end
            end
        end
        gutters[index + 1] = widest
    end

    -- A rail whose source has another box under it in the same column cannot
    -- descend where it stands: a column of its own stands reserved beside every
    -- such source.
    local extra = {}
    for index = 0, many - 1 do
        extra[index + 1] = 0
    end
    for _, edge in ipairs(edges) do
        if not wall_edge(cluster_of, edge) then
            local start = layer[edge.from]
            local stop = layer[edge.to]
            if start ~= nil and stop ~= nil and stop ~= start + 1 then
                if bands[start + 1][#bands[start + 1]] ~= edge.from then
                    extra[start + 1] = extra[start + 1] + 1
                end
            end
        end
    end

    local lefts = {}
    local x = 0
    for index = 0, many - 2 do
        lefts[#lefts + 1] = x
        x = x + widths[index + 1] + extra[index + 1] + gutters[index + 1]
    end
    lefts[#lefts + 1] = x
    local full = x + widths[many] + extra[many]

    local rails = 0
    for _, edge in ipairs(edges) do
        if not wall_edge(cluster_of, edge) then
            local from = layer[edge.from]
            local to = layer[edge.to]
            if from ~= nil and to ~= nil and to ~= from + 1 then
                rails = rails + 1
            end
        end
    end
    local base = tall
    if rails > 0 then
        base = tall + rails + 1
    end

    -- Labels are placed before the card is cut: a gutter whose labelled edges
    -- outnumber the rows the boxes leave free takes rows of its own past the
    -- picture, and the card grows to hold them.
    local gutter_rows, grow = {}, 0
    for index = 0, many - 2 do
        local chosen = gutter_label_rows(edges, layer, mid_of, index, tall, base)
        gutter_rows[index + 1] = chosen
        if chosen.grow > grow then
            grow = chosen.grow
        end
    end
    local height = base + grow

    local grid = grid_new(height, full)
    for index = 0, many - 1 do
        local band = bands[index + 1]
        local left = lefts[index + 1]
        local span = widths[index + 1]
        for _, name in ipairs(band) do
            local cluster = cluster_of[name]
            if cluster ~= nil then
                grid = flow_container_slot(
                    grid,
                    left,
                    top_of[name],
                    span,
                    cluster.title or name,
                    cluster.card or {},
                    flip,
                    full
                )
            else
                grid = flow_box(
                    grid,
                    left,
                    top_of[name],
                    span,
                    label_of[name],
                    shape_of[name],
                    flip,
                    full
                )
            end
        end
    end

    -- The gutter between two columns: each edge crossing it arms a cell at its
    -- source row, a cell at its target row, and the cells between them. A label of
    -- the gutter takes the row picked for it above, which no head row and no other
    -- label holds.
    for index = 0, many - 2 do
        local first = lefts[index + 1] + widths[index + 1] + extra[index + 1]
        local last = first + gutters[index + 1] - 1
        local rows = gutter_rows[index + 1].rows
        local arms = flow_arms_new(tall)
        local labels, heads, origins = {}, {}, {}
        for at = 0, #edges - 1 do
            local edge = edges[at + 1]
            local name, to = edge.from, edge.to
            if layer[name] == index and layer[to] == index + 1 then
                local start = mid_of[name]
                local stop = mid_of[to]
                local dashed = edge.dashed or false
                local thick = edge.thick or false
                local from_end = edge.from_end or "none"
                local to_end = edge.to_end or "arrow"
                flow_arms_set(arms, start, "l", dashed, thick)
                flow_arms_set(arms, stop, "r", dashed, thick)
                if start ~= stop then
                    if start < stop then
                        flow_arms_set(arms, start, "d", dashed, thick)
                        flow_arms_set(arms, stop, "u", dashed, thick)
                    else
                        flow_arms_set(arms, start, "u", dashed, thick)
                        flow_arms_set(arms, stop, "d", dashed, thick)
                    end
                    local lo = math.min(start, stop)
                    local hi = math.max(start, stop)
                    for row = lo + 1, hi - 1 do
                        flow_arms_set(arms, row, "u", dashed, thick)
                        flow_arms_set(arms, row, "d", dashed, thick)
                    end
                end
                -- The dash run belongs to the row the head stands on: the line
                -- leaves the source, turns in the gutter, and runs beside its
                -- arrowhead.
                if last > first + 1 then
                    for cell = first + 1, last - 1 do
                        grid = flow_run_put(grid, cell, stop, "─", dashed, flip, full, thick)
                    end
                end
                heads[#heads + 1] = { row = stop, kind = to_end, dashed = dashed, thick = thick }
                -- The source end takes the first cell the edge holds past the
                -- source's border: the cell a straight crossing opens with.
                if from_end ~= "none" and start == stop then
                    origins[#origins + 1] = {
                        row = start,
                        kind = from_end,
                        dashed = dashed,
                        thick = thick,
                    }
                end
                local row = rows[at + 1]
                if row >= 0 then
                    labels[#labels + 1] = { row = row, label = edge.label }
                end
            end
        end
        -- A gutter of no cells has no column of its own to write: the arrowhead
        -- stands in the source box's border and the target box keeps its wall.
        if gutters[index + 1] > 0 then
            for row = 0, tall - 1 do
                local glyph = flow_styled(arms[row + 1])
                if glyph ~= "" then
                    grid = flow_put(grid, first, row, glyph, flip, full)
                end
            end
        end
        -- The source end goes down after the arms, so the head stands in the first
        -- cell of the crossing rather than under a junction it shares the cell
        -- with.
        if gutters[index + 1] > 0 and first < last then
            for _, origin in ipairs(origins) do
                grid = flow_end_put(
                    grid, first, origin.row, origin.kind, "◀", 1, 0, flip, full,
                    origin.dashed, origin.thick
                )
            end
        end
        -- The arrowhead goes down last, so a one-cell gutter reads as the arrow it
        -- carries rather than as the junction it shares the cell with.
        for _, head in ipairs(heads) do
            grid = flow_end_put(
                grid, last, head.row, head.kind, "▶", -1, 0, flip, full,
                head.dashed, head.thick
            )
        end
        for _, label in ipairs(labels) do
            grid = flow_text(grid, label.label, first + 1, label.row, flip, full)
        end
    end

    -- A rail carries an edge that does not reach the next column: down out of the
    -- source, across below the boxes, and up into the target. A source with another
    -- box under it has no room to descend where it stands: the rail turns out of
    -- the column on the free row below the box and descends in the cell reserved
    -- beside the band. Both walks read the picture the boxes and the arrows between
    -- them drew, so one rail never reroutes another.
    local drawn = grid_copy(grid)
    local rail = 0
    local taken = {}
    local owned = {}
    for index = 0, many - 1 do
        taken[index + 1] = 0
    end
    for _, edge in ipairs(edges) do
        local name, to = edge.from, edge.to
        local dashed = edge.dashed or false
        local thick = edge.thick or false
        local from_end = edge.from_end or "none"
        local to_end = edge.to_end or "arrow"
        if not wall_edge(cluster_of, edge) then
            local start = layer[name]
            local stop = layer[to]
            if start ~= nil and stop ~= nil and stop ~= start + 1 then
                local below = mid_of[name] + 1
                local above = mid_of[to] + 1
                local from = flow_center(lefts[start + 1], widths[start + 1])
                local into = flow_center(lefts[stop + 1], widths[stop + 1])
                local across = tall + 1 + rail
                local lo = math.min(from, into)
                local hi = math.max(from, into)
                rail = rail + 1
                owned = rail_own(owned, from, below, true, true, false, true, dashed, thick)
                grid = flow_put(grid, from, below, rail_glyph(owned, from, below), flip, full)
                if bands[start + 1][#bands[start + 1]] == name then
                    for row = below + 1, across - 1 do
                        owned = rail_own(owned, from, row, false, false, true, true, dashed, thick)
                        grid = flow_put(grid, from, row, rail_glyph(owned, from, row), flip, full)
                    end
                    -- The source end takes the first cell of that descent, under
                    -- the `┬` joint the source's own border carries.
                    if from_end ~= "none" then
                        grid = flow_end_put(
                            grid, from, below + 1, from_end, "▲", 0, 1, flip, full, dashed, thick
                        )
                    end
                    local leftward = into < from
                    local run = rail_run_lr(grid, owned, lo + 1, hi, across, flip, full, dashed, thick)
                    grid = run.grid
                    owned = run.owned
                    owned = rail_own(owned, from, across, leftward, not leftward, true, false, dashed, thick)
                    grid = flow_put(grid, from, across, rail_glyph(owned, from, across), flip, full)
                    owned = rail_own(owned, into, across, not leftward, leftward, true, false, dashed, thick)
                    grid = flow_put(grid, into, across, rail_glyph(owned, into, across), flip, full)
                else
                    local side = lefts[start + 1] + widths[start + 1] + taken[start + 1]
                    taken[start + 1] = taken[start + 1] + 1
                    lo = math.min(into, side)
                    hi = math.max(into, side)
                    owned = rail_own(owned, from, below + 1, false, true, true, false, dashed, thick)
                    grid = flow_put(grid, from, below + 1, rail_glyph(owned, from, below + 1), flip, full)
                    local along = rail_run_lr(
                        grid, owned, from + 1, side, below + 1, flip, full, dashed, thick
                    )
                    grid = along.grid
                    owned = along.owned
                    owned = rail_own(owned, side, below + 1, true, false, false, true, dashed, thick)
                    grid = flow_put(grid, side, below + 1, rail_glyph(owned, side, below + 1), flip, full)
                    for row = below + 2, across - 1 do
                        owned = rail_own(owned, side, row, false, false, true, true, dashed, thick)
                        grid = flow_put(grid, side, row, rail_glyph(owned, side, row), flip, full)
                    end
                    owned = rail_own(owned, side, across, true, false, true, false, dashed, thick)
                    grid = flow_put(grid, side, across, rail_glyph(owned, side, across), flip, full)
                    local run = rail_run_lr(grid, owned, lo + 1, hi, across, flip, full, dashed, thick)
                    grid = run.grid
                    owned = run.owned
                    owned = rail_own(owned, into, across, false, true, true, false, dashed, thick)
                    grid = flow_put(grid, into, across, rail_glyph(owned, into, across), flip, full)
                end
                -- How far up the chain climbs: the cells the boxes leave clear
                -- between the rail's own row and the head, and nothing else. The
                -- grid holds the card mirrored when the flow reads right to left, so
                -- the walk reads the column the chain wrote in.
                local column = into
                if flip then
                    column = full - 1 - into
                end
                local meet = across
                local reach = across - 1
                while reach > above do
                    if grid_at(drawn, column, reach, " ") ~= " " then
                        break
                    end
                    meet = reach
                    reach = reach - 1
                end
                for row = meet, across - 1 do
                    owned = rail_own(owned, into, row, false, false, true, true, dashed, thick)
                    grid = flow_put(grid, into, row, rail_glyph(owned, into, row), flip, full)
                end
                grid = flow_end_put(
                    grid, into, above + 1, to_end, "▲", 0, 1, flip, full, dashed, thick
                )
                local label = edge.label
                if label ~= "" and (hi - lo) > (cell_length(label) + 4) then
                    grid = flow_text(grid, label, lo + 2, across, flip, full)
                end
            end
        end
    end

    local out = {}
    for _, row in ipairs(grid) do
        out[#out + 1] = table.concat(row)
    end
    return out
end

-- ─── rows, top to bottom ────────────────────────────────────────────────────

-- Whether the `span` cells from `at` on `row` meet a cell a label holds.
local function rail_label_holds(labels, at, row, span)
    for _, cell in ipairs(labels) do
        if cell.row == row and cell.at < at + span and at < cell.to then
            return true
        end
    end
    return false
end

-- Whether a cell a label holds stands in the column `at` between the rows `from`
-- and `to`, both ends included: the cells a descent would cut through.
local function rail_label_crosses(labels, at, from, to)
    for _, cell in ipairs(labels) do
        if cell.row >= from and cell.row <= to and cell.at <= at and at < cell.to then
            return true
        end
    end
    return false
end

-- A rail's dash run from `from` up to `to` on `row`: every cell joins the
-- reservation and draws the arms both rails there hold. A cell a label holds is
-- left alone: a run stops at the text instead of cutting the character that
-- stands in it.
local function rail_run_tb(grid, owned, labels, from, to, row, dashed, thick)
    local out = grid
    local cells = owned
    for at = from, to - 1 do
        if not rail_label_holds(labels, at, row, 1) then
            cells = rail_own(cells, at, row, true, true, false, false, dashed, thick)
            out = grid_put(out, at, row, rail_glyph(cells, at, row))
        end
    end
    return { grid = out, owned = cells }
end

-- A run of `count` cells holding `ch`.
local function flow_repeat(ch, count)
    local size = math.max(count, 0)
    local out = {}
    for index = 1, size do
        out[index] = ch
    end
    return table.concat(out)
end

-- The column a state card's connector leaves its box at. The chain convention
-- drops the vertical from the box's own center; a column that falls past the
-- target's top wall comes back onto the wall, so the head always stands over the
-- wall it points at.
local function flow_chain_drop(source, left, span)
    return math.min(math.max(left, source), left + span - 1)
end

-- Whether a connector's descent finds every cell of its column blank: the rows a
-- band leaves between a box and the elbow carry that band's note rows.
local function flow_drop_clear(grid, x, from, to)
    for row = from, to - 1 do
        if grid_at(grid, x, row, " ") ~= " " then
            return false
        end
    end
    return true
end

-- The column a connector descends in: the chain drop while the cells under it
-- are blank, and otherwise the cell nearest it along the target's top wall that
-- is.
local function flow_drop_pick(grid, drop, left, span, from, to)
    if flow_drop_clear(grid, drop, from, to) then
        return drop
    end
    local best = drop
    local kept = -1
    for at = left, left + span - 1 do
        if flow_drop_clear(grid, at, from, to) then
            local gap = math.max(at - drop, drop - at)
            if kept < 0 or gap < kept then
                best = at
                kept = gap
            end
        end
    end
    return best
end

-- One container's box: a titled top wall, the card its members drew between the
-- walls with a cell of padding, and a bottom wall.
local function flow_container_box(grid, left, top, span, title, card, full)
    local inner = span - 4
    local used = cell_length(title) + 5
    local top_row = "┌─ " .. title .. " " .. flow_repeat("─", span - used) .. "┐"
    local out = flow_text(grid, top_row, left, top, false, full)
    local row = top + 1
    for _, line in ipairs(card) do
        local room = inner - cell_length(line)
        out = flow_text(
            out,
            "│ " .. line .. flow_repeat(" ", room) .. " │",
            left,
            row,
            false,
            full
        )
        row = row + 1
    end
    local bottom = "└" .. flow_repeat("─", span - 2) .. "┘"
    return flow_text(out, bottom, left, top + #card + 1, false, full)
end

-- ─── state note rows ───────────────────────────────────────────────────────

-- The widest `note: ` row a group of notes draws, its prefix and the cell of
-- padding either side of it included, and nothing at all for a block that holds
-- none.
local function flow_note_need(texts)
    if #texts == 0 then
        return 0
    end
    local widest = 0
    for _, text in ipairs(texts) do
        local wide = cell_length(text) + 8
        if wide > widest then
            widest = wide
        end
    end
    return widest
end

-- The cells a state's band gives it: its box's own width, or the width of a note
-- row it carries when that is wider.
local function flow_note_cells(wide, texts)
    return math.max(wide, flow_note_need(texts))
end

-- One `note: <text>` row drawn into `room` cells. A text too wide for them is cut
-- with `…`.
local function flow_note_row(text, room)
    return "note: " .. label_cut(text, math.max(room - 6, 1))
end

-- A state's note rows, drawn from `start` down, a cell in from the box's left
-- wall and inside the cells its `span`-wide state's band gives it.
local function flow_note_plate(grid, texts, left, start, span, full)
    local cells = flow_note_cells(span, texts)
    local out = grid
    local row = start
    for _, text in ipairs(texts) do
        out = flow_text(out, flow_note_row(text, cells - 2), left + 1, row, false, full)
        row = row + 1
    end
    return out
end

-- The free notes: the notes naming an id no line declares, standing below every
-- band and every rail, one row each, a cell in from the card's left edge.
local function flow_note_tail(grid, texts, start, full)
    local out = grid
    local row = start
    for _, text in ipairs(texts) do
        out = flow_text(out, flow_note_row(text, full - 2), 1, row, false, full)
        row = row + 1
    end
    return out
end

-- The notes a block attaches, split by whether the id a note names is one the
-- scope draws: `of` holds the texts of each state's notes in source order, and
-- `free` the notes naming an id no line declares.
local function flow_notes_split(notes, names)
    local of = {}
    local free = {}
    for _, note in ipairs(notes) do
        if holds(names, note.state) then
            local held = of[note.state] or {}
            held[#held + 1] = note.text
            of[note.state] = held
        else
            free[#free + 1] = note.text
        end
    end
    return { of = of, free = free }
end

-- The card's lines for a vertical flow. Layers become rows; the gutter is the
-- channel's depth between the rows under a layer, and the room two boxes of a
-- layer keep.
local function flow_rows_tb(graph, flip, gutter)
    if gutter == nil then
        gutter = FLOW_GUTTER
    end
    local nodes = graph.nodes
    local edges = graph.edges
    local names = {}
    for _, node in ipairs(nodes) do
        names[#names + 1] = node.name
    end
    local layer = flow_layers(names, edges)
    local bands = flow_columns(names, layer)
    local many = #bands
    local label_of, shape_of, bar_of, rows_of = {}, {}, {}, {}
    for _, node in ipairs(nodes) do
        label_of[node.name] = node.label
        shape_of[node.name] = node.shape or ""
        bar_of[node.name] = node.bar or ""
        rows_of[node.name] = node.rows or {}
    end
    local cluster_list = graph.clusters or {}
    local cluster_of = {}
    for _, cluster in ipairs(cluster_list) do
        cluster_of[cluster.id] = cluster
    end
    -- The notes the block attaches to its states, and the ones that name no drawn id.
    local split = flow_notes_split(graph.notes or {}, names)
    local notes_of, free = split.of, split.free
    local widths, heights = {}, {}
    for _, node in ipairs(nodes) do
        local name = node.name
        local cluster = cluster_of[name]
        local wide, tall
        if cluster ~= nil then
            local card = cluster.card or {}
            local inner = 0
            for _, line in ipairs(card) do
                local one = cell_length(line)
                if one > inner then
                    inner = one
                end
            end
            local title = cluster.title or name
            wide = math.max(inner + 4, cell_length(title) + 6)
            tall = #card + 2
        elseif bar_of[name] ~= "" then
            -- A bar is its own one-row run: no walls stand around it, and the label
            -- it was declared with is never drawn.
            wide = FLOW_BAR_SPAN
            tall = 1
        else
            -- A box's size is the longest of its title and member rows, plus the
            -- walls and the cells its shape spends; a rows box is taller.
            local size = flow_node_size(label_of[name], shape_of[name], rows_of[name])
            wide = size.wide
            tall = size.tall
        end
        widths[name] = wide
        heights[name] = tall + #(notes_of[name] or {})
    end

    -- Boxes of one layer stand shoulder to shoulder, in the order the block named
    -- them. A state carrying notes reserves the width of the widest note row beside
    -- its box, so the annotation stands inside its own band.
    local left_of, band_width = {}, {}
    for _, band in ipairs(bands) do
        local at = 0
        for _, name in ipairs(band) do
            left_of[name] = at
            local cells = flow_note_cells(widths[name], notes_of[name] or {})
            at = at + cells + gutter
        end
        band_width[#band_width + 1] = at - gutter
    end
    local across = largest(band_width)
    local channel = flow_channel_depth(gutter)

    -- An edge that does not reach the next layer runs down a channel of its own
    -- beside the boxes, so no box ever has a line through it. An edge that names a
    -- container is a wall connection, never a rail, so it reserves no channel.
    local rails = 0
    for _, edge in ipairs(edges) do
        if cluster_of[edge.from] == nil and cluster_of[edge.to] == nil then
            local from = layer[edge.from]
            local to = layer[edge.to]
            if from ~= nil and to ~= nil and to ~= from + 1 then
                rails = rails + 1
            end
        end
    end
    -- The state family draws its connector by the chain convention: the box's
    -- bottom border stays whole, and the vertical drops from the box's own center
    -- with the head in the row under it.
    local chain = graph.state or false
    local out_of, into_of = {}, {}
    for _, edge in ipairs(edges) do
        local up = layer[edge.from]
        local down = layer[edge.to]
        if up ~= nil and down ~= nil and down == up + 1 then
            local name, ending = edge.from, edge.to
            out_of[name] = (out_of[name] or 0) + 1
            into_of[ending] = (into_of[ending] or 0) + 1
        end
    end

    -- A transition label stands beside its arrowhead, so the card is as wide as the
    -- widest label placed there needs.
    local labelled = 0
    for _, edge in ipairs(edges) do
        if edge.label ~= "" then
            local name, ending = edge.from, edge.to
            local up = layer[name]
            local down = layer[ending]
            if up ~= nil and down ~= nil and down == up + 1 then
                local source = flow_center(left_of[name], widths[name])
                local target = flow_center(left_of[ending], widths[ending])
                local alone = (out_of[name] or 0) == 1 and (into_of[ending] or 0) == 1
                local tip = target
                if chain and alone and bar_of[name] == "" then
                    tip = flow_chain_drop(source, left_of[ending], widths[ending])
                end
                local need = tip + 2 + cell_length(edge.label)
                if need > labelled then
                    labelled = need
                end
            end
        end
    end
    local edge_width = across
    if rails > 0 then
        edge_width = across + rails * 2
    end
    -- A free note stands below every band, so its row sets the card's width alone.
    local full = math.max(math.max(edge_width, labelled), flow_note_need(free))

    -- Bands take the height of their tallest member: a container band holds the
    -- card its members drew, a plain box is three rows, and a bar one.
    local band_heights = {}
    for _, band in ipairs(bands) do
        local tallest = 1
        for _, name in ipairs(band) do
            local one = heights[name]
            if one > tallest then
                tallest = one
            end
        end
        band_heights[#band_heights + 1] = tallest
    end
    local starts = {}
    local at = 0
    for index = 0, many - 1 do
        starts[#starts + 1] = at
        at = at + band_heights[index + 1] + channel
    end
    -- The card ends where the last band's tallest box does.
    local last_top = starts[#starts]
    local last_height = 0
    for _, name in ipairs(bands[many]) do
        local one = heights[name]
        if one > last_height then
            last_height = one
        end
    end
    local body = last_top + last_height
    -- The free notes take their own rows at the card's foot, under every rail.
    local height = body + rails + #free
    local grid = grid_new(height, full)
    local mid_of, bottom_of = {}, {}
    for index = 0, many - 1 do
        local band = bands[index + 1]
        local top = starts[index + 1]
        for _, name in ipairs(band) do
            local span = widths[name]
            local cluster = cluster_of[name]
            if cluster ~= nil then
                grid = flow_container_box(
                    grid, left_of[name], top, span,
                    cluster.title or name, cluster.card or {}, full
                )
            elseif bar_of[name] ~= "" then
                grid = flow_bar(grid, left_of[name], top, span, false, full)
            else
                grid = flow_node_box(
                    grid, left_of[name], top, span,
                    label_of[name], shape_of[name], rows_of[name], false, full
                )
            end
            -- A note stands under its state's box, inside the band its box stands in:
            -- a transition leaves the box below the last of them.
            local mine = notes_of[name] or {}
            local base = top + heights[name] - #mine
            grid = flow_note_plate(grid, mine, left_of[name], base, span, full)
            -- A bar is one row, so the row a line meets it on is the row it draws.
            local mid = top + 1
            if bar_of[name] ~= "" then
                mid = top
            end
            mid_of[name] = mid
            bottom_of[name] = top + heights[name] - 1
        end
    end

    for index = 0, many - 2 do
        local elbow = starts[index + 1] + band_heights[index + 1]
        local head_row = (elbow + channel) - 1
        local arms = flow_arms_new(full)
        local arrows = {}
        for _, edge in ipairs(edges) do
            local name, to = edge.from, edge.to
            if layer[name] == index and layer[to] == index + 1 then
                local from = flow_center(left_of[name], widths[name])
                local into = flow_center(left_of[to], widths[to])
                local alone = (out_of[name] or 0) == 1 and (into_of[to] or 0) == 1
                local straight = chain and alone
                local bar_from = bar_of[name]
                local bar_to = bar_of[to]
                -- A bar's line is its own run, so a transition leaves it from one
                -- of its cells: the drop a straight chain slides over the target
                -- comes back to the bar.
                local drop = from
                if straight then
                    drop = flow_chain_drop(from, left_of[to], widths[to])
                end
                if bar_from ~= "" then
                    local own = left_of[name]
                    drop = math.min(math.max(drop, own), own + widths[name] - 1)
                end
                local dashed = edge.dashed or false
                local thick = edge.thick or false
                local from_end = edge.from_end or "none"
                local to_end = edge.to_end or "arrow"
                local below = bottom_of[name]
                -- A note's row stands in the cells below a box: a drop on its text
                -- comes back beside it.
                if straight and bar_from == "" then
                    drop = flow_drop_pick(grid, drop, left_of[to], widths[to], below + 1, elbow)
                end
                -- The clamped drop is the bar's own cell, never the target's: a bar
                -- source keeps the head over the box it points at.
                local tip = into
                if straight and bar_from == "" then
                    tip = drop
                end
                if not chain then
                    grid = flow_carve_put(grid, from, below, thick)
                end
                for row = below + 1, elbow - 1 do
                    grid = flow_run_put(grid, drop, row, "│", dashed, false, full, thick)
                end
                -- A bar has no border to keep whole and none to carve: its own row
                -- is the line the transition meets, so the meet cell draws the
                -- mixed junction `╪` where the run leaves or lands.
                if bar_from ~= "" then
                    grid = grid_put(grid, drop, mid_of[name], "╪")
                end
                if bar_to ~= "" then
                    grid = grid_put(grid, tip, mid_of[to], "╪")
                end
                flow_arms_set(arms, drop, "u", dashed, thick)
                flow_arms_set(arms, tip, "d", dashed, thick)
                if drop ~= tip then
                    if tip > drop then
                        flow_arms_set(arms, drop, "r", dashed, thick)
                        flow_arms_set(arms, tip, "l", dashed, thick)
                    else
                        flow_arms_set(arms, drop, "l", dashed, thick)
                        flow_arms_set(arms, tip, "r", dashed, thick)
                    end
                    local lo = math.min(drop, tip)
                    local hi = math.max(drop, tip)
                    for at = lo + 1, hi - 1 do
                        flow_arms_set(arms, at, "l", dashed, thick)
                        flow_arms_set(arms, at, "r", dashed, thick)
                    end
                end
                -- The source end stands in the first cell under the source's border,
                -- where the edge runs straight through it.
                local origin = nil
                if from_end ~= "none" then
                    origin = { at = drop, row = below + 1, kind = from_end }
                end
                arrows[#arrows + 1] = {
                    at = tip,
                    label = edge.label,
                    kind = to_end,
                    origin = origin,
                    dashed = dashed,
                    thick = thick,
                }
            end
        end
        for at = 0, full - 1 do
            local glyph = flow_styled(arms[at + 1])
            if glyph ~= "" then
                grid = grid_put(grid, at, elbow, glyph)
            end
        end
        grid = flow_channel_run(grid, arrows, elbow, head_row, full)
        for _, arrow in ipairs(arrows) do
            grid = flow_end_put(
                grid, arrow.at, head_row, arrow.kind, "▼", 0, -1, false, full,
                arrow.dashed, arrow.thick
            )
            local origin = arrow.origin
            if origin ~= nil then
                local cell = arms[origin.at + 1]
                if not (cell.l or cell.r) then
                    grid = flow_end_put(
                        grid, origin.at, origin.row, origin.kind, "▲", 0, 1, false, full,
                        arrow.dashed, arrow.thick
                    )
                end
            end
        end
        -- A label takes the cells right of its arrowhead, up to whatever stands next
        -- on that row: another arrowhead, a label placed before it, or the card's
        -- edge. A run too short for the text cuts it with `…`.
        local held = {}
        for _, arrow in ipairs(arrows) do
            local label = arrow.label
            if label ~= "" then
                local at = arrow.at + 2
                local room = full - at
                for _, head in ipairs(arrows) do
                    if head.at > at and (head.at - 1 - at) < room then
                        room = head.at - 1 - at
                    end
                end
                for _, cell in ipairs(held) do
                    if cell.from <= at and cell.to > at then
                        room = 0
                    end
                    if cell.from > at and (cell.from - 1 - at) < room then
                        room = cell.from - 1 - at
                    end
                end
                if room > 0 then
                    local shown = label_cut(label, room)
                    if cell_length(shown) <= room then
                        grid = flow_text(grid, shown, at, head_row, false, full)
                        held[#held + 1] = { from = at, to = at + cell_length(shown) }
                    end
                end
            end
        end
    end

    -- The channels: out of the source along its own row as far as the boxes leave it
    -- clear, down into a row of its own when a box stands on that way, beside the
    -- boxes, and left into the target. A tail writes only where no box drew, and a
    -- rail with no such way out of its source is left out of the card rather than
    -- cut through a box to reach its channel.
    local drawn = grid_copy(grid)
    local rail = 0
    local floor_row = body
    local owned = {}
    local turn_taken = {}
    local labels = {}
    for _, edge in ipairs(edges) do
        local name, to = edge.from, edge.to
        local dashed = edge.dashed or false
        local thick = edge.thick or false
        local from_end = edge.from_end or "none"
        local to_end = edge.to_end or "arrow"
        -- A container is a wall box to the rails: a rank-skip edge that touches
        -- one is left out of the card rather than routed through its chrome.
        local dropped = cluster_of[name] ~= nil or cluster_of[to] ~= nil
        if not dropped then
            local start = layer[name]
            local stop = layer[to]
            if start == nil or stop == nil or stop == start + 1 then
                dropped = true
            end
        end
        local here, there, out, back, channel_x = 0, 0, 0, 0, 0
        local row_end, turn, turned = 0, -1, false
        if not dropped then
            here = mid_of[name]
            there = mid_of[to]
            out = left_of[name] + widths[name] - 1
            back = left_of[to] + widths[to] - 1
            channel_x = across + 1 + rail * 2
            -- How far along its own row the tail runs: the cells the boxes leave
            -- clear, and nothing else.
            row_end = out
            for at = out + 1, channel_x - 1 do
                if grid_at(drawn, at, here, " ") ~= " " then
                    break
                end
                row_end = at
            end
            -- A box standing in that row leaves the tail the cells before it, and
            -- the one it turns down in has to be clear all the way to the rail's
            -- own row, unclaimed by another rail and free of any label already
            -- placed.
            turned = row_end < (channel_x - 1)
            if turned then
                for at = out + 1, row_end do
                    local clear = true
                    for down = here + 1, floor_row - 1 do
                        if grid_at(drawn, at, down, " ") ~= " " then
                            clear = false
                            break
                        end
                    end
                    if rail_label_crosses(labels, at, here + 1, floor_row) then
                        clear = false
                    end
                    if clear and not holds(turn_taken, at) then
                        turn = at
                    end
                end
                -- Neither the row nor a cell of it reaches the channel: the edge is
                -- drawn nowhere rather than over the boxes that block it.
                if turn < 0 then
                    dropped = true
                else
                    turn_taken[#turn_taken + 1] = turn
                end
            end
        end
        if not dropped then
            rail = rail + 1
            local text_row = here
            if turned then
                text_row = floor_row
            end
            local text_from = out
            if turned then
                text_from = turn
            end
            -- A rail into its own source lands its head on the row the text would
            -- take, in the cell past that source's border.
            local free_at = text_from + 1
            if text_row == there and (back + 2) > free_at then
                free_at = back + 2
            end
            local room = channel_x - 1 - free_at
            local text, text_at = "", 0
            if room > 0 and edge.label ~= "" then
                local shown = label_cut(edge.label, room)
                local at = channel_x - 1 - cell_length(shown)
                local span = cell_length(shown)
                -- The cut keeps a character of the text, so a run of one cell comes
                -- back one cell too long. Such a run carries no label.
                if span <= room and at >= free_at
                    and not rail_label_holds(labels, at, text_row, span) then
                    text = shown
                    text_at = at
                    labels[#labels + 1] = { at = at, to = at + span, row = text_row }
                end
            end
            if turned then
                -- A box stands in the row: the tail turns down before it, reaches
                -- the channel along the rail's own row, and climbs beside the boxes.
                local leave = rail_run_tb(
                    grid, owned, labels, out + 1, turn, here, dashed, thick
                )
                grid = leave.grid
                owned = leave.owned
                owned = rail_own(owned, turn, here, true, false, false, true, dashed, thick)
                grid = grid_put(grid, turn, here, rail_glyph(owned, turn, here))
                for down = here + 1, floor_row - 1 do
                    owned = rail_own(owned, turn, down, false, false, true, true, dashed, thick)
                    grid = grid_put(grid, turn, down, rail_glyph(owned, turn, down))
                end
                owned = rail_own(owned, turn, floor_row, false, true, true, false, dashed, thick)
                grid = grid_put(grid, turn, floor_row, rail_glyph(owned, turn, floor_row))
                local along = rail_run_tb(
                    grid, owned, labels, turn + 1, channel_x, floor_row, dashed, thick
                )
                grid = along.grid
                owned = along.owned
                owned = rail_own(owned, channel_x, floor_row, true, false, true, false, dashed, thick)
                grid = grid_put(grid, channel_x, floor_row, rail_glyph(owned, channel_x, floor_row))
                for down = there + 1, floor_row - 1 do
                    owned = rail_own(owned, channel_x, down, false, false, true, true, dashed, thick)
                    grid = grid_put(grid, channel_x, down, rail_glyph(owned, channel_x, down))
                end
                owned = rail_own(owned, channel_x, there, true, false, false, true, dashed, thick)
                grid = grid_put(grid, channel_x, there, rail_glyph(owned, channel_x, there))
                floor_row = floor_row + 1
            else
                -- The row is clear to the channel: the tail joins it where it stands.
                local upward = there < here
                local leave = rail_run_tb(
                    grid, owned, labels, out + 1, channel_x, here, dashed, thick
                )
                grid = leave.grid
                owned = leave.owned
                owned = rail_own(
                    owned, channel_x, here, true, false, upward, not upward, dashed, thick
                )
                grid = grid_put(grid, channel_x, here, rail_glyph(owned, channel_x, here))
                local lo = math.min(here, there)
                local hi = math.max(here, there)
                for _, down in ipairs(nu_range(lo + 1, hi)) do
                    owned = rail_own(owned, channel_x, down, false, false, true, true, dashed, thick)
                    grid = grid_put(grid, channel_x, down, rail_glyph(owned, channel_x, down))
                end
                owned = rail_own(
                    owned, channel_x, there, true, false, not upward, upward, dashed, thick
                )
                grid = grid_put(grid, channel_x, there, rail_glyph(owned, channel_x, there))
            end
            -- The target side joins the channel and comes back over the cells the
            -- boxes leave clear, so a sibling standing right of the target keeps its
            -- borders and its label.
            local meet = channel_x
            local reach = channel_x - 1
            while reach > back do
                if grid_at(drawn, reach, there, " ") ~= " " then
                    break
                end
                meet = reach
                reach = reach - 1
            end
            local meet_run = rail_run_tb(grid, owned, labels, meet, channel_x, there, dashed, thick)
            grid = meet_run.grid
            owned = meet_run.owned
            grid = flow_end_put(
                grid, back + 1, there, to_end, "◀", 1, 0, false, full, dashed, thick
            )
            -- The source end stands in the first cell past the source's border; a
            -- run that turns there keeps its corner.
            if from_end ~= "none" and turn ~= (out + 1) then
                grid = flow_end_put(
                    grid, out + 1, here, from_end, "◀", 1, 0, false, full, dashed, thick
                )
            end
            if text ~= "" then
                grid = flow_text(grid, text, text_at, text_row, false, full)
            end
        end
    end

    grid = flow_note_tail(grid, free, floor_row, full)
    local lines = {}
    for index = 0, floor_row + #free - 1 do
        local row = grid[index + 1]
        if row ~= nil then
            lines[#lines + 1] = trim_right(table.concat(row))
        end
    end
    if not flip then
        return lines
    end
    local flipped = {}
    for index = #lines, 1, -1 do
        local cells = {}
        for _, char in ipairs(clusters(lines[index])) do
            cells[#cells + 1] = flow_vflip(char)
        end
        flipped[#flipped + 1] = table.concat(cells)
    end
    return flipped
end

-- ─── the width ladder ───────────────────────────────────────────────────────

-- The two standing direction ladders, declared ahead of the container pass that
-- calls them: a container's card runs through them while a card may itself hold
-- a container.
local flow_rows_horizontal
local flow_rows_vertical
local flow_refit
local flow_channel_rungs

-- Whether every row of a layout fits the card. A row is measured in graphemes,
-- the unit the layout places its cells in, and after its trailing blanks drop.
local function flow_rows_fit(rows, width)
    for _, row in ipairs(rows) do
        if cell_length(trim_right(row)) > width then
            return false
        end
    end
    return true
end

-- The graph record with its note texts cut to the budget.
local function flow_noted_cut(graph, budget)
    local notes = graph.notes or {}
    if #notes == 0 then
        return graph
    end
    local cut = {}
    for index, note in ipairs(notes) do
        local copy = copy_of(note)
        copy.text = label_cut(note.text, budget)
        cut[index] = copy
    end
    local out = copy_of(graph)
    out.notes = cut
    return out
end

-- The same graph with every label, every note text and every container title cut
-- to the budget. A title rides its box's top wall, so it takes the same cut the
-- boxes do when the level has to shrink.
local function flow_relabel(graph, budget)
    local nodes = {}
    for index, node in ipairs(graph.nodes) do
        local copy = copy_of(node)
        copy.label = label_cut(node.label, budget)
        nodes[index] = copy
    end
    local out = copy_of(graph)
    out.nodes = nodes
    out = flow_noted_cut(out, budget)
    local clusters = out.clusters or {}
    if #clusters > 0 then
        local cut = {}
        for index, cluster in ipairs(clusters) do
            local copy = copy_of(cluster)
            copy.title = label_cut(cluster.title or cluster.id, budget)
            cut[index] = copy
        end
        out.clusters = cut
    end
    return out
end

-- The longest label, container title or note text, in graphemes, the vertical
-- layout may keep and still fit the width. The ladder stops at two cells while
-- that layer still fits and drops to one when it does not.
local function flow_label_budget(graph, width)
    local labels = {}
    for _, node in ipairs(graph.nodes) do
        labels[#labels + 1] = cell_length(node.label)
    end
    for _, cluster in ipairs(graph.clusters or {}) do
        labels[#labels + 1] = cell_length(cluster.title or cluster.id)
    end
    for _, note in ipairs(graph.notes or {}) do
        labels[#labels + 1] = cell_length(note.text)
    end
    local longest = largest(labels)
    local budget = math.max(math.min(longest - 1, width), 2)
    while budget > 2 do
        if flow_rows_fit(flow_rows_tb(flow_relabel(graph, budget), false), width) then
            return budget
        end
        budget = budget - 1
    end
    local compact = flow_relabel(graph, 2)
    if flow_rows_fit(flow_rows_tb(compact, false), width) then
        return 2
    end
    return 1
end

-- Every container's card, drawn innermost first: the inner layout runs at the
-- level's budget — the enclosing width minus the walls and padding it spends —
-- through the standing direction ladders. The container's title is cut to that
-- same budget before the box is sized.
local function flow_cluster_cards(graph, width)
    local clusters = graph.clusters or {}
    if #clusters == 0 then
        return graph
    end
    local budget = math.max(width - 6, 2)
    local done = {}
    for _, cluster in ipairs(clusters) do
        local title = label_cut(cluster.title or cluster.id, budget)
        local sub = flow_cluster_cards(cluster, budget)
        local dir = cluster.dir or "TB"
        local card = {}
        if #sub.nodes > 0 then
            if dir == "LR" then
                card = flow_rows_horizontal(sub, false, budget)
            elseif dir == "RL" then
                card = flow_rows_horizontal(sub, true, budget)
            elseif dir == "BT" then
                card = flow_rows_vertical(sub, true, budget)
            else
                card = flow_rows_vertical(sub, false, budget)
            end
        end
        local copy = copy_of(sub)
        copy.title = title
        copy.card = card
        done[#done + 1] = copy
    end
    local out = copy_of(graph)
    out.clusters = done
    return out
end

-- A horizontal flow that cannot fit its card. The channel between two columns is
-- the first thing to go — down the rungs from its own depth to two, one and none;
-- when even the tight row is too wide the whole block turns vertical.
flow_rows_horizontal = function(graph, flip, width, channel)
    if channel == nil then
        channel = FLOW_GUTTER
    end
    for _, gutter in ipairs(flow_channel_rungs(channel)) do
        local rows = flow_rows_lr(graph, flip, gutter)
        if flow_rows_fit(rows, width) then
            return rows
        end
    end
    return flow_rows_vertical(graph, false, width, channel)
end

-- The channel depths the fit ladder tries in turn: the depth the family asked
-- for, then the landed two, one and none.
flow_channel_rungs = function(channel)
    if channel == FLOW_GUTTER then
        return { FLOW_GUTTER, 1, 0 }
    end
    return { channel, FLOW_GUTTER, 1, 0 }
end

-- A vertical flow that cannot fit its card. A mirror keeps every width, so the
-- fit is measured on the rows drawn one way and answers both; a drawing too wide
-- for the card is refitted, and a refitted drawing that still does not fit closes
-- the bands up down the channel rungs. No rung fits only when the bands are wider
-- than the card on their own, so the tightest bands are answered.
flow_rows_vertical = function(graph, flip, width, channel)
    if channel == nil then
        channel = FLOW_GUTTER
    end
    local rows = flow_rows_tb(graph, false, channel)
    if flow_rows_fit(rows, width) then
        if flip then
            return flow_rows_tb(graph, true, channel)
        end
        return rows
    end
    local fitted = flow_refit(graph, width)
    for _, gutter in ipairs(flow_channel_rungs(channel)) do
        local tight = flow_rows_tb(fitted, false, gutter)
        if flow_rows_fit(tight, width) then
            if flip then
                return flow_rows_tb(fitted, true, gutter)
            end
            return tight
        end
    end
    if flip then
        return flow_rows_tb(fitted, true, 0)
    end
    return flow_rows_tb(fitted, false, 0)
end

-- The graph that fits `width`, or the narrowest this ladder can reach. The labels
-- and container titles are cut to the budget the widest layer can keep; a
-- container's card is baked once at the budget it was handed, so an enclosing
-- pass that needs a narrower card re-runs the card pass at each smaller width.
flow_refit = function(graph, width)
    local cut = flow_relabel(graph, flow_label_budget(graph, width))
    if #(cut.clusters or {}) == 0 then
        return cut
    end
    local out = cut
    local at = width
    while at >= 2 do
        local candidate = flow_cluster_cards(cut, at)
        out = candidate
        if flow_rows_fit(flow_rows_tb(candidate, false), width) then
            return candidate
        end
        at = at - 1
    end
    return out
end

-- One card line as it prints: the blanks after the last drawn cell dropped, and
-- the line cut to the card's width when even the tightest drawing stands wider
-- than the card.
local function flow_line_fit(line, width)
    if width < 1 then
        return ""
    end
    local drawn = trim_right(line)
    if cell_length(drawn) <= width then
        return drawn
    end
    return trim_right(cell_slice(drawn, 1, width))
end

-- The card for a flowchart-family block: the direction's layered layout, its
-- mirror for the direction that flows the other way, the width ladder when the
-- drawing does not fit, and the verbatim source for a block this renderer does
-- not accept.
local function render_flowchart(content, width)
    local ok, parsed = pcall(parse_flowchart, content)
    if not ok then
        return fallback_card(content, width)
    end
    local graph = flow_cluster_cards(parsed, width)
    local dir = graph.dir
    local rows
    if dir == "LR" then
        rows = flow_rows_horizontal(graph, false, width)
    elseif dir == "RL" then
        rows = flow_rows_horizontal(graph, true, width)
    elseif dir == "TB" then
        rows = flow_rows_vertical(graph, false, width)
    else
        rows = flow_rows_vertical(graph, true, width)
    end
    local out = {}
    for index, row in ipairs(rows) do
        out[index] = flow_line_fit(row, width)
    end
    return table.concat(out, "\n")
end

-- ─── the block parse ────────────────────────────────────────────────────────

-- The block family's parse entry point and its card, declared ahead of the two
-- sections that spell them out: the tool boundary parses through the first and
-- the family table draws through the second.
local parse_block
local render_block

-- The most column bands a block block may declare. A band holds a box at least
-- three cells wide plus the two-cell gutter, so this many bands already stand
-- wider than any card the renderer draws; a count past it is a typo, not a grid,
-- and rejecting it here keeps the draw from allocating a band per declared
-- column.
local BLOCK_COLUMNS_MAX = 32

-- The cells every two boxes of a grid keep between them.
local BLOCK_GAP = 2

do
    -- The span a `:<n>` tail names, one band for a block that names none.
    local function block_span_of(raw)
        if raw == nil then
            return 1
        end
        return tonumber(raw)
    end

    -- The label a block draws: the text its bracket names, or the id itself for a
    -- block that names none.
    local function block_node_label(id, label)
        local text = plain_label(label)
        if text == "" then
            return id
        end
        return text
    end

    -- The declarations one line carries: a block line names its blocks separated
    -- by blanks, and a blank inside a bracket, a paren or a brace belongs to the
    -- label it stands in, so the split only falls on a blank at the top level.
    local function block_decls_of(statement)
        local out = {}
        local held = {}
        local depth = 0
        for _, ch in ipairs(clusters(statement)) do
            if ch == "[" or ch == "(" or ch == "{" then
                depth = depth + 1
                held[#held + 1] = ch
            elseif ch == "]" or ch == ")" or ch == "}" then
                if depth > 0 then
                    depth = depth - 1
                end
                held[#held + 1] = ch
            elseif (ch == " " or ch == "\t") and depth == 0 then
                if #held > 0 then
                    out[#out + 1] = table.concat(held)
                    held = {}
                end
            else
                held[#held + 1] = ch
            end
        end
        if #held > 0 then
            out[#out + 1] = table.concat(held)
        end
        return out
    end

    -- One scope of a block block: its items, its edges and the column count its
    -- own `columns` line declares, inherited from the enclosing scope when it
    -- declares none. A `block:<id>[:<span>]` opens a composite whose own scope runs
    -- to its `end`. Every reject names the statement as written and the physical
    -- line it sits on.
    local function block_scope_of(entries, at, inherited, family, inner)
        local total = #entries
        local items, edges = {}, {}
        local columns = inherited
        local index = at
        while index <= total do
            local entry = entries[index]
            local statement = entry.statement
            local line = entry.line
            if statement == "end" then
                if not inner then
                    error(string.format(
                        "  line %d: %s\n  why: no block to close",
                        line, statement
                    ), 0)
                end
                return {
                    items = items,
                    edges = edges,
                    columns = columns,
                    next = index + 1,
                    closed = true,
                }
            end
            if statement:sub(1, 6) == "block:" then
                local id, span = statement:match("^block:([A-Za-z0-9_.%-]+):([0-9]+)$")
                if id == nil then
                    id = statement:match("^block:([A-Za-z0-9_.%-]+)$")
                end
                if id == nil then
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable %s statement",
                        line, statement, family
                    ), 0)
                end
                local sub = block_scope_of(entries, index + 1, columns, family, true)
                if not sub.closed then
                    error(string.format(
                        "  line %d: %s\n  why: block never closed",
                        line, statement
                    ), 0)
                end
                items[#items + 1] = {
                    kind = "composite",
                    id = id,
                    title = id,
                    span = block_span_of(span),
                    line = line,
                    statement = statement,
                    columns = sub.columns,
                    items = sub.items,
                    edges = sub.edges,
                }
                index = sub.next
            elseif statement:sub(1, 8) == "columns " then
                local word = trim(statement:match("^columns%s+(.+)$") or "")
                if word == "auto" then
                    error(string.format(
                        "  line %d: %s\n  why: the auto balance is not supported",
                        line, statement
                    ), 0)
                end
                local count = nil
                if word:match("^[+-]?%d+$") then
                    count = tonumber(word)
                end
                if count == nil or count < 1 then
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable %s statement",
                        line, statement, family
                    ), 0)
                end
                if count > BLOCK_COLUMNS_MAX then
                    error(string.format(
                        "  line %d: %s\n  why: the columns count is too large",
                        line, statement
                    ), 0)
                end
                columns = count
                index = index + 1
            elseif columns == nil then
                error(string.format(
                    "  line %d: %s\n  why: columns is not declared",
                    line, statement
                ), 0)
            elseif statement:sub(1, 6) == "style " or statement:sub(1, 10) == "classDef " then
                index = index + 1
            else
                local read = flow_edges_of(statement, false)
                if read ~= nil then
                    for _, pair in ipairs(read) do
                        edges[#edges + 1] = {
                            from = pair.from,
                            to = pair.to,
                            label = pair.label,
                            from_end = pair.from_end or "none",
                            to_end = pair.to_end or "arrow",
                            line = line,
                            statement = statement,
                        }
                    end
                else
                    for _, decl in ipairs(block_decls_of(statement)) do
                        local head, digits = decl:match("^(.-):([0-9]+)$")
                        local text, span = nil, 1
                        if head ~= nil and head ~= "" then
                            text = trim(head)
                            span = tonumber(digits)
                        else
                            text = trim(decl)
                        end
                        if text == "space" then
                            items[#items + 1] = {
                                kind = "space",
                                span = span,
                                line = line,
                                statement = statement,
                            }
                        else
                            local node = flow_endpoint_of(text)
                            if node == nil then
                                error(string.format(
                                    "  line %d: %s\n  why: not a recognizable %s statement",
                                    line, statement, family
                                ), 0)
                            end
                            if span > columns then
                                error(string.format(
                                    "  line %d: %s\n  why: the span is wider than the columns",
                                    line, statement
                                ), 0)
                            end
                            items[#items + 1] = {
                                kind = "block",
                                id = node.id,
                                label = block_node_label(node.id, node.label),
                                shape = node.shape,
                                span = span,
                                line = line,
                                statement = statement,
                            }
                        end
                    end
                end
                index = index + 1
            end
        end
        return { items = items, edges = edges, columns = columns, next = index, closed = false }
    end

    -- The items of one scope placed on the grid: each takes the next free band of
    -- its row and wraps to the next row when its span does not fit the bands that
    -- remain. A composite's own items are placed by the columns its scope declares.
    local function block_place(items, columns)
        local out = {}
        local row = 0
        local col = 0
        for _, item in ipairs(items) do
            local span = item.span
            if span > columns then
                error(string.format(
                    "  line %d: %s\n  why: the span is wider than the columns",
                    item.line, item.statement
                ), 0)
            end
            if col + span > columns then
                row = row + 1
                col = 0
            end
            local placed = copy_of(item)
            placed.row = row
            placed.col = col
            if placed.kind == "composite" then
                placed.items = block_place(placed.items, placed.columns)
            end
            out[#out + 1] = placed
            col = col + span
        end
        return out
    end

    -- The placed box an id names in one scope, or `nil` for an id the scope does
    -- not draw as a box.
    local function block_box_of(items, id)
        for _, one in ipairs(items) do
            if one.kind == "block" and one.id == id then
                return one
            end
        end
        return nil
    end

    -- The connectors of one scope checked: each links two boxes of the scope, and
    -- one that names a box the scope does not draw throws. A box connected to
    -- itself has no run this renderer draws, so it throws too.
    local function block_verify(items, edges)
        for _, edge in ipairs(edges) do
            if edge.from == edge.to then
                error(string.format(
                    "  line %d: %s\n  why: a box cannot connect to itself",
                    edge.line, edge.statement
                ), 0)
            end
            if block_box_of(items, edge.from) == nil then
                error(string.format(
                    "  line %d: %s\n  why: no block named %s",
                    edge.line, edge.statement, edge.from
                ), 0)
            end
            if block_box_of(items, edge.to) == nil then
                error(string.format(
                    "  line %d: %s\n  why: no block named %s",
                    edge.line, edge.statement, edge.to
                ), 0)
            end
        end
        for _, item in ipairs(items) do
            if item.kind == "composite" then
                block_verify(item.items, item.edges)
            end
        end
    end

    -- The grid record a block block declares: its columns, its placed items —
    -- every composite carrying its own placed items — and its connectors, checked
    -- against the boxes the scope draws.
    parse_block = function(content)
        local statements = statements_of(content)
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local header = statements[1].statement
        local header_line = statements[1].line
        local words = split_row((header:gsub("%s+", " ")), " ")
        local family = words[1]
        if family ~= "block" and family ~= "block-beta" then
            error(string.format("  line %d: %s\n  why: unknown family", header_line, family), 0)
        end
        if #words > 1 then
            error(string.format(
                "  line %d: %s\n  why: not a recognizable %s statement",
                header_line, header, family
            ), 0)
        end
        local body = {}
        for index = 2, #statements do
            body[#body + 1] = statements[index]
        end
        local scope = block_scope_of(body, 1, nil, family, false)
        if scope.columns == nil then
            error(string.format(
                "  line %d: %s\n  why: columns is not declared",
                header_line, header
            ), 0)
        end
        local items = block_place(scope.items, scope.columns)
        block_verify(items, scope.edges)
        return { family = family, columns = scope.columns, items = items, edges = scope.edges }
    end

    -- The longest label or composite title a scope tree carries.
    local function block_longest(items)
        local longest = 0
        for _, item in ipairs(items) do
            if item.kind == "block" then
                longest = math.max(longest, cell_length(item.label))
            elseif item.kind == "composite" then
                longest = math.max(longest, cell_length(item.title), block_longest(item.items))
            end
        end
        return longest
    end

    -- How wide the bands one box spans are: the bands themselves and the gutter
    -- between them.
    local function block_span_width(bands, col, span)
        local held = 0
        for at = 0, span - 1 do
            held = held + bands[col + at + 1]
        end
        return held + BLOCK_GAP * (span - 1)
    end

    -- The x each column band starts at: every band carries its own width and the
    -- gutter after it.
    local function block_band_xs(bands)
        local xs = {}
        local at = 0
        for index, wide in ipairs(bands) do
            xs[index] = at
            at = at + wide + BLOCK_GAP
        end
        return xs
    end

    -- One scope's grid drawn: the bands its items fill, every box and composite
    -- painted at its band, every connector drawn between them, and the rows
    -- answered as text lines with the trailing blanks dropped. The bands run only
    -- as far as the last one an item holds, so a `columns` line wider than the
    -- block uses costs no allocation.
    local block_scope_draw

    -- The width a box, a `space` or a composite takes: the label its bracket names
    -- and the two walls around it, a composite the wider of its own children and
    -- its title.
    local function block_item_shape(item, cut)
        if item.kind == "composite" then
            local inner = block_scope_draw(item.items, item.edges, cut)
            local title = label_cut(item.title, cut)
            local inner_width = 0
            for _, row in ipairs(inner) do
                inner_width = math.max(inner_width, cell_length(row))
            end
            local wide = math.max(inner_width + 4, cell_length(title) + 5)
            local tall = math.max(#inner + 2, 3)
            return { wide = wide, tall = tall, lines = inner, title = title }
        end
        if item.kind == "space" then
            return { wide = 3, tall = 3, lines = {}, title = "" }
        end
        local label = label_cut(item.label, cut)
        local wide = math.max(5, cell_length(label) + 4 + flow_shape_extra(item.shape))
        return { wide = wide, tall = 3, lines = {}, title = label }
    end

    -- A composite's walls: its top and bottom border, its two sides, and the title
    -- the top border carries, the way the flowchart's container walls draw them.
    local function block_wall(grid, x, y, wide, tall, title, full)
        local out = grid
        for at = 1, wide - 2 do
            out = grid_put(out, x + at, y, "─")
            out = grid_put(out, x + at, y + tall - 1, "─")
        end
        for at = 1, tall - 2 do
            out = grid_put(out, x, y + at, "│")
            out = grid_put(out, x + wide - 1, y + at, "│")
        end
        out = grid_put(out, x, y, "┌")
        out = grid_put(out, x + wide - 1, y, "┐")
        out = grid_put(out, x, y + tall - 1, "└")
        out = grid_put(out, x + wide - 1, y + tall - 1, "┘")
        if title ~= "" then
            out = flow_text(out, " " .. title .. " ", x + 2, y, false, full)
        end
        return out
    end

    -- The one-bend elbow between two boxes that share neither a row nor a column:
    -- the run leaves its source box's border at the box centre, drops (or climbs)
    -- to the gap row beside the target box, turns there and runs across to the
    -- target's centre, where the head lands on the target's border.
    local function block_elbow(grid, from, to, sx, tx)
        local out = grid
        local down = to.item.row > from.item.row
        local right = tx > sx
        local lo = math.min(sx, tx) + 1
        local hi = math.max(sx, tx) - 1
        local turn = to.y + 3
        if down then
            turn = to.y - 1
            out = grid_put(out, sx, from.y + 2, "┬")
            for at = from.y + 3, turn - 1 do
                out = grid_put(out, sx, at, "│")
            end
            out = grid_put(out, sx, turn, right and "└" or "┘")
        else
            out = grid_put(out, sx, from.y, "┴")
            for at = turn + 1, from.y - 1 do
                out = grid_put(out, sx, at, "│")
            end
            out = grid_put(out, sx, turn, right and "┌" or "┐")
        end
        for _, at in ipairs(nu_range(lo, hi + 1)) do
            out = grid_put(out, at, turn, "─")
        end
        return grid_put(out, tx, turn, down and "▼" or "▲")
    end

    -- One connector drawn: a straight run between the two boxes, its head at the
    -- end the edge names. Boxes that share a row join across the gutter between
    -- them; boxes that share their centre join down the rows between them; boxes
    -- that share neither join by the elbow.
    local function block_connect(grid, placed, edge)
        local from, to = nil, nil
        for _, one in ipairs(placed) do
            if one.item.id == edge.from then
                from = from or one
            end
            if one.item.id == edge.to then
                to = to or one
            end
        end
        if from == nil or to == nil then
            return grid
        end
        if from.x == to.x and from.y == to.y then
            return grid
        end
        local from_row = from.item.row
        local to_row = to.item.row
        local out = grid
        if from_row == to_row then
            local y = from.y + 1
            local left, right = from, to
            if from.x > to.x then
                left, right = to, from
            end
            local start = left.x + left.wide
            local stop = right.x - 1
            if start > stop then
                return out
            end
            for _, at in ipairs(nu_range(start, stop + 1)) do
                local aimed = "─"
                if edge.to == right.item.id then
                    if at == stop then
                        aimed = "▶"
                    end
                elseif at == start then
                    aimed = "◀"
                end
                out = grid_put(out, at, y, aimed)
            end
            return out
        end
        local upper, lower = from, to
        if from_row > to_row then
            upper, lower = to, from
        end
        local x = flow_center(upper.x, upper.wide)
        local ahead = flow_center(to.x, to.wide)
        local mine = flow_center(from.x, from.wide)
        if mine ~= ahead then
            return block_elbow(grid, from, to, mine, ahead)
        end
        local top = upper.y + 2
        local bottom = lower.y
        out = grid_put(out, x, top, "┬")
        for at = top + 1, bottom - 1 do
            out = grid_put(out, x, at, "│")
        end
        if edge.to == lower.item.id then
            return grid_put(out, x, bottom - 1, "▼")
        end
        return grid_put(out, x, top + 1, "▲")
    end

    block_scope_draw = function(items, edges, cut)
        if #items == 0 then
            return {}
        end
        local shapes, naturals, heights = {}, {}, {}
        for index, item in ipairs(items) do
            local shape = block_item_shape(item, cut)
            shapes[index] = shape
            naturals[index] = shape.wide
            heights[index] = shape.tall
        end
        local used = 1
        for _, item in ipairs(items) do
            used = math.max(used, item.col + item.span)
        end
        local bands = {}
        for index = 1, used do
            bands[index] = 0
        end
        for index, item in ipairs(items) do
            if item.span == 1 then
                bands[item.col + 1] = math.max(bands[item.col + 1], naturals[index])
            end
        end
        for index, item in ipairs(items) do
            local span = item.span
            if span > 1 then
                local have = block_span_width(bands, item.col, span)
                local need = naturals[index] - have
                if need > 0 then
                    bands[item.col + span] = bands[item.col + span] + need
                end
            end
        end
        local widths = {}
        for index, item in ipairs(items) do
            widths[index] = math.max(naturals[index], block_span_width(bands, item.col, item.span))
        end
        local xs = block_band_xs(bands)
        local grid_width = 1
        for index, item in ipairs(items) do
            grid_width = math.max(grid_width, xs[item.col + 1] + widths[index])
        end
        local row_count = 1
        for _, item in ipairs(items) do
            row_count = math.max(row_count, item.row + 1)
        end
        local tops = {}
        local at = 0
        for row = 0, row_count - 1 do
            local tall = 0
            for index, item in ipairs(items) do
                if item.row == row then
                    tall = math.max(tall, heights[index])
                end
            end
            tops[#tops + 1] = at
            at = at + tall + 1
        end
        local grid_height = 1
        if at > 1 then
            grid_height = at - 1
        end
        local placed = {}
        for index, item in ipairs(items) do
            placed[index] = {
                item = item,
                x = xs[item.col + 1],
                y = tops[item.row + 1],
                wide = widths[index],
                tall = heights[index],
                shape = shapes[index],
            }
        end
        local grid = grid_new(grid_height, grid_width)
        for _, part in ipairs(placed) do
            local item = part.item
            local shape = part.shape
            if item.kind == "block" then
                grid = flow_box(
                    grid, part.x, part.y, part.wide, shape.title, item.shape, false, grid_width
                )
            elseif item.kind == "composite" then
                grid = block_wall(
                    grid, part.x, part.y, part.wide, part.tall, shape.title, grid_width
                )
                local line_at = part.y + 1
                for _, line in ipairs(shape.lines) do
                    grid = flow_text(grid, line, part.x + 2, line_at, false, grid_width)
                    line_at = line_at + 1
                end
            end
        end
        for _, edge in ipairs(edges) do
            grid = block_connect(grid, placed, edge)
        end
        local out = {}
        for index, row in ipairs(grid) do
            out[index] = trim_right(table.concat(row))
        end
        return out
    end

    -- The card for a block block: the grid its `columns` line names, its labels cut
    -- to the budget the card's width can keep, and the verbatim source for a block
    -- this renderer does not accept — the parse throws at the line it rejects.
    render_block = function(content, width)
        local ok, parsed = pcall(parse_block, content)
        if not ok then
            return fallback_card(content, width)
        end
        local items = parsed.items
        local edges = parsed.edges
        local cut = block_longest(items)
        local lines = block_scope_draw(items, edges, cut)
        while not flow_rows_fit(lines, width) and cut > 1 do
            cut = cut - 1
            lines = block_scope_draw(items, edges, cut)
        end
        local out = {}
        for index, row in ipairs(lines) do
            out[index] = flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end
end

-- ─── the class parse ────────────────────────────────────────────────────────

-- The class family's parse entry point and its card, declared ahead of the
-- section that spells them out.
local parse_class
local render_class

do
    -- The relation separators, each with the ends and the line style it names.
    -- The two diamond forms carry their glyph at both ends. The longer tokens
    -- stand first so a run that starts one of them reads as that form.
    local CLASS_SEPARATORS = {
        { token = "<|--", from = "triangle-open", to = "none", dashed = false },
        { token = "--|>", from = "none", to = "triangle-open", dashed = false },
        { token = "*--", from = "diamond-fill", to = "diamond-fill", dashed = false },
        { token = "--*", from = "diamond-fill", to = "diamond-fill", dashed = false },
        { token = "o--", from = "diamond-open", to = "diamond-open", dashed = false },
        { token = "--o", from = "diamond-open", to = "diamond-open", dashed = false },
        { token = "<..", from = "arrow", to = "none", dashed = true },
        { token = "..>", from = "none", to = "arrow", dashed = true },
        { token = "<--", from = "arrow", to = "none", dashed = false },
        { token = "-->", from = "none", to = "arrow", dashed = false },
        { token = "..", from = "none", to = "none", dashed = true },
        { token = "--", from = "none", to = "none", dashed = false },
    }

    -- Where a class box stands in the node list, or `nil` for one no statement
    -- declared.
    local function class_index_of(nodes, id)
        for index, one in ipairs(nodes) do
            if one.name == id then
                return index
            end
        end
        return nil
    end

    -- The node list with a class box declared: a new box carries the label its
    -- bracket names, or its id when it names none, and the namespace scope it
    -- stands in; a box already standing takes a label a later declaration gives it
    -- and keeps its rows.
    local function class_declare(nodes, id, label, scope)
        local at = class_index_of(nodes, id)
        if at == nil then
            local shown = label
            if shown == "" then
                shown = id
            end
            nodes[#nodes + 1] = {
                name = id,
                label = shown,
                shape = "",
                bar = "",
                rows = {},
                scope = scope,
            }
            return nodes
        end
        if label == "" then
            return nodes
        end
        nodes[at].label = label
        return nodes
    end

    -- The node list with one member row appended to a class box, the box declared
    -- first when no statement named it yet.
    local function class_add_row(nodes, id, text, scope)
        class_declare(nodes, id, "", scope)
        local at = class_index_of(nodes, id)
        local rows = nodes[at].rows
        rows[#rows + 1] = { kind = "text", text = text }
        return nodes
    end

    -- The namespace a statement opens: its id, or `nil` for a statement that opens
    -- none.
    local function class_namespace_of(statement)
        return statement:match("^namespace%s+([A-Za-z0-9_.%-]+)%s*{$")
    end

    -- The class box a statement declares: its id, the label its bracket names, and
    -- whether the statement opens a body the following lines fill.
    local function class_box_of(statement)
        local id, rest = statement:match("^class%s+([A-Za-z0-9_.%-~]+)(.*)$")
        if id == nil then
            return nil
        end
        local label = ""
        if rest:sub(1, 1) == "[" then
            local held = rest:match("^%[([^%]]*)%]")
            if held == nil then
                return nil
            end
            label = held
            rest = rest:sub(#held + 3)
        end
        local open = false
        if rest:match("^%s*{$") then
            open = true
        elseif not rest:match("^%s*$") then
            return nil
        end
        return { id = id, label = plain_label(label), open = open }
    end

    -- One `Foo : member` line: the class it appends to and the row text as
    -- written.
    local function class_member_of(statement)
        local id, text = statement:match("^([A-Za-z0-9_.%-~]+)%s*:%s*(.+)$")
        if id == nil then
            return nil
        end
        local written = trim(text)
        if written == "" then
            return nil
        end
        return { id = id, text = written }
    end

    -- A note: `note for <id> "text"` attaches to a class box, and a floating
    -- `note "text"` names no box, so the notes split hands it to the card's foot.
    local function class_note_of(statement)
        local id, text = statement:match('^note%s+for%s+([A-Za-z0-9_.%-]+)%s+"([^"]*)"$')
        if id ~= nil then
            local shown = trim(text)
            if shown ~= "" then
                return { state = id, text = shown }
            end
        end
        local free = statement:match('^note%s+"([^"]*)"$')
        if free ~= nil then
            local shown = trim(free)
            if shown ~= "" then
                return { state = "", text = shown }
            end
        end
        return nil
    end

    -- One side of a relation: the class it names and the cardinality string written
    -- beside it, before the id or after it.
    local function class_side_of(text)
        local rest = trim(text)
        local before = nil
        if rest:sub(1, 1) == '"' then
            local held = rest:match('^"([^"]*)"')
            if held == nil then
                return nil
            end
            local after_quote = rest:sub(#held + 3)
            rest = after_quote:match("^%s+(.*)$")
            if rest == nil then
                return nil
            end
            before = held
        end
        local id, tail = rest:match("^([A-Za-z0-9_.%-~]+)(.*)$")
        if id == nil then
            return nil
        end
        local after = nil
        if tail ~= "" then
            after = tail:match('^%s+"([^"]*)"$')
            if after == nil then
                return nil
            end
        end
        local card = ""
        if before ~= nil then
            card = before
        elseif after ~= nil then
            card = after
        end
        return { id = id, card = card }
    end

    -- The separator one relation head carries: the leftmost token of the table
    -- that still leaves a right-hand side to read, and where it stands.
    local function class_separator_of(text)
        for at = 1, #text do
            for _, one in ipairs(CLASS_SEPARATORS) do
                if text:sub(at, at + #one.token - 1) == one.token then
                    local tail = text:sub(at + #one.token)
                    if tail:match("^%s*%S") then
                        return one, at
                    end
                end
            end
        end
        return nil, 0
    end

    -- The edge a relation statement declares: its two boxes, the ends and the line
    -- style its separator names, and the label its cardinalities fold into — the
    -- two strings joined by `·`, with a written label appended after the fold.
    -- `nil` answers a statement that is no relation.
    local function class_relation_of(statement)
        local head, written = statement:match("^(.-)%s*:%s*(.+)$")
        if head == nil or head == "" then
            head = statement
            written = ""
        else
            written = trim(written)
        end
        local sep, at = class_separator_of(head)
        if sep == nil then
            return nil
        end
        local left = class_side_of(head:sub(1, at - 1))
        local right = class_side_of(head:sub(at + #sep.token))
        if left == nil or right == nil then
            return nil
        end
        local cards = {}
        if left.card ~= "" then
            cards[#cards + 1] = left.card
        end
        if right.card ~= "" then
            cards[#cards + 1] = right.card
        end
        local fold = table.concat(cards, " · ")
        local label = written
        if fold ~= "" then
            if written == "" then
                label = fold
            else
                label = fold .. " " .. written
            end
        end
        return {
            from = left.id,
            to = right.id,
            label = label,
            dashed = sep.dashed,
            from_end = sep.from,
            to_end = sep.to,
        }
    end

    -- The statement kind one line of a class block declares: the reader its kind
    -- names and the record that reader answered, or `nil` for a line the vocabulary
    -- does not name. The readers are tried in the order the vocabulary lists them,
    -- so a `Foo : member` line never reads as a relation and a `note for Foo "x"`
    -- line never reads as a class box.
    local function class_read_of(statement)
        local note = class_note_of(statement)
        if note ~= nil then
            return { kind = "note", note = note }
        end
        local space = class_namespace_of(statement)
        if space ~= nil then
            return { kind = "namespace", id = space }
        end
        local box = class_box_of(statement)
        if box ~= nil then
            return { kind = "box", box = box }
        end
        local member = class_member_of(statement)
        if member ~= nil then
            return { kind = "member", member = member }
        end
        local relation = class_relation_of(statement)
        if relation ~= nil then
            return { kind = "relation", relation = relation }
        end
        return nil
    end

    -- The scope key of the namespace frames one class stands under: the open
    -- namespace ids joined by `/`, and empty where the block stands at the root.
    local class_scope_key

    class_scope_key = function(frames)
        local ids = {}
        for _, one in ipairs(frames) do
            if one.kind == "namespace" then
                ids[#ids + 1] = one.id
            end
        end
        return table.concat(ids, "/")
    end

    -- The chain of namespace ids a class stands in: its scope split into the ids
    -- each level names, and nothing for a class the block draws at the root.
    local function class_chain_of(name, nodes)
        local held = nil
        for _, one in ipairs(nodes) do
            if one.name == name then
                held = one
                break
            end
        end
        if held == nil then
            return {}
        end
        if held.scope == "" then
            return {}
        end
        return split_row(held.scope, "/")
    end

    -- How deep the scope two chains share reaches: the count of leading namespace
    -- ids they have in common.
    local function class_shared_depth(one, two)
        local most = math.min(#one, #two)
        local at = 0
        while at < most do
            if one[at + 1] ~= two[at + 1] then
                break
            end
            at = at + 1
        end
        return at
    end

    -- The id one relation end carries at a scope: the node's own id where its scope
    -- is that scope, and the child namespace's id where the node stands below it.
    local function class_lifted(name, chain, depth)
        if #chain == depth then
            return name
        end
        return chain[depth + 1]
    end

    -- One scope's record: its own class boxes, then the namespaces it holds in
    -- declaration order, the edges and the notes it owns, and the records of the
    -- namespaces nested in it. A scope carrying no note leaves the field out, so a
    -- block without one reads as it always did.
    local function class_scope_of(key, spaces, nodes, edges, notes)
        local shown = {}
        for _, one in ipairs(nodes) do
            if one.scope == key then
                local copy = copy_of(one)
                copy.scope = nil
                shown[#shown + 1] = copy
            end
        end
        local kids = {}
        for _, one in ipairs(spaces) do
            local parent = {}
            for index = 1, #one.path - 1 do
                parent[index] = one.path[index]
            end
            if table.concat(parent, "/") == key then
                kids[#kids + 1] = one
            end
        end
        for _, one in ipairs(kids) do
            shown[#shown + 1] = {
                name = one.id,
                label = one.title,
                shape = "",
                bar = "",
                rows = {},
            }
        end
        local below = {}
        for _, one in ipairs(kids) do
            local sub = class_scope_of(table.concat(one.path, "/"), spaces, nodes, edges, notes)
            local held = {
                id = one.id,
                title = one.title,
                dir = "TB",
                state = false,
                nodes = sub.nodes,
                edges = sub.edges,
                clusters = sub.clusters,
            }
            if sub.notes ~= nil and #sub.notes > 0 then
                held.notes = sub.notes
            end
            below[#below + 1] = held
        end
        local mine = {}
        for _, one in ipairs(edges) do
            if table.concat(one.chain, "/") == key then
                mine[#mine + 1] = one.edge
            end
        end
        local held_notes = {}
        for _, one in ipairs(notes) do
            if table.concat(one.chain, "/") == key then
                held_notes[#held_notes + 1] = one.note
            end
        end
        local held = { nodes = shown, edges = mine, clusters = below }
        if #held_notes > 0 then
            held.notes = held_notes
        end
        return held
    end

    -- The graph a class block declares: its class boxes with the rows their bodies
    -- and member lines gave them — nested in the namespace containers the block drew
    -- — its relations, and the notes it carries. Every reject names the statement
    -- as written, its physical line, and the family the header declared.
    parse_class = function(content)
        local statements = statements_of(content)
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local header = statements[1].statement
        local header_line = statements[1].line
        local family = split_row(header, " ")[1]
        if family ~= "classDiagram" and family ~= "classDiagram-v2" then
            error(string.format("  line %d: %s\n  why: unknown family", header_line, family), 0)
        end
        local nodes, edges, notes, spaces, frames = {}, {}, {}, {}, {}
        for index = 2, #statements do
            local statement = statements[index].statement
            local line = statements[index].line
            local top = frames[#frames]
            if top ~= nil and top.kind == "class" then
                if statement == "}" then
                    frames[#frames] = nil
                else
                    class_add_row(nodes, top.id, statement, class_scope_key(frames))
                end
            elseif statement == "}" then
                if #frames == 0 then
                    error(string.format(
                        "  line %d: %s\n  why: no class body to close",
                        line, statement
                    ), 0)
                end
                frames[#frames] = nil
            elseif statement:sub(1, 10) ~= "direction " then
                local read = class_read_of(statement)
                if read == nil then
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable %s statement",
                        line, statement, family
                    ), 0)
                elseif read.kind == "note" then
                    notes[#notes + 1] = read.note
                elseif read.kind == "namespace" then
                    local path = {}
                    local key = class_scope_key(frames)
                    if key ~= "" then
                        for _, one in ipairs(split_row(key, "/")) do
                            if one ~= "" then
                                path[#path + 1] = one
                            end
                        end
                    end
                    path[#path + 1] = read.id
                    spaces[#spaces + 1] = {
                        id = read.id,
                        title = read.id,
                        path = path,
                        line = line,
                        statement = statement,
                    }
                    frames[#frames + 1] = {
                        kind = "namespace",
                        id = read.id,
                        line = line,
                        statement = statement,
                    }
                elseif read.kind == "box" then
                    class_declare(nodes, read.box.id, read.box.label, class_scope_key(frames))
                    if read.box.open then
                        frames[#frames + 1] = {
                            kind = "class",
                            id = read.box.id,
                            line = line,
                            statement = statement,
                        }
                    end
                elseif read.kind == "member" then
                    class_add_row(nodes, read.member.id, read.member.text, class_scope_key(frames))
                else
                    local relation = read.relation
                    if relation.from == relation.to then
                        error(string.format(
                            "  line %d: %s\n  why: the edge connects %s to itself",
                            line, statement, relation.from
                        ), 0)
                    end
                    class_declare(nodes, relation.from, "", class_scope_key(frames))
                    class_declare(nodes, relation.to, "", class_scope_key(frames))
                    edges[#edges + 1] = {
                        from = relation.from,
                        to = relation.to,
                        label = relation.label,
                        dashed = relation.dashed,
                        thick = false,
                        from_end = relation.from_end,
                        to_end = relation.to_end,
                    }
                end
            end
        end
        if #frames > 0 then
            local left = frames[#frames]
            local why = "class body never closed"
            if left.kind == "namespace" then
                why = "namespace never closed"
            end
            error(string.format(
                "  line %d: %s\n  why: %s",
                left.line, left.statement, why
            ), 0)
        end
        local scoped = {}
        for _, one in ipairs(edges) do
            local from_chain = class_chain_of(one.from, nodes)
            local to_chain = class_chain_of(one.to, nodes)
            local shared = class_shared_depth(from_chain, to_chain)
            local chain = {}
            for index = 1, shared do
                chain[index] = from_chain[index]
            end
            local edge = copy_of(one)
            edge.from = class_lifted(one.from, from_chain, shared)
            edge.to = class_lifted(one.to, to_chain, shared)
            scoped[#scoped + 1] = { chain = chain, edge = edge }
        end
        -- A note stands in the namespace of the class it annotates, so a note for a
        -- class inside a namespace draws under its box inside the walls; a floating
        -- note names no box and stays at the card's foot.
        local scoped_notes = {}
        for _, one in ipairs(notes) do
            local chain = {}
            if one.state ~= "" then
                chain = class_chain_of(one.state, nodes)
            end
            scoped_notes[#scoped_notes + 1] = { chain = chain, note = one }
        end
        local root = class_scope_of("", spaces, nodes, scoped, scoped_notes)
        local graph = {
            dir = "TB",
            state = false,
            nodes = root.nodes,
            edges = root.edges,
            clusters = root.clusters,
        }
        if root.notes ~= nil and #root.notes > 0 then
            graph.notes = root.notes
        end
        return graph
    end

    -- The card for a class block: the namespace cards baked, the layered vertical
    -- card the graph draws, every line held to the width when the drawing stands
    -- wider, and the verbatim source for a block this renderer does not accept.
    render_class = function(content, width)
        local ok, parsed = pcall(parse_class, content)
        if not ok then
            return fallback_card(content, width)
        end
        local graph = flow_cluster_cards(parsed, width)
        local rows = flow_rows_tb(graph, false)
        local out = {}
        for index, row in ipairs(rows) do
            out[index] = flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end
end

-- ─── the er, requirement, c4, pie and sequence families ─────────────────────

-- The families this slice lands. Each is built inside its own function so its
-- helper tables stay out of the chunk's own local budget, and its parse and its
-- card land in one table the family dispatch reads.
local LATE = {}

-- ─── er ─────────────────────────────────────────────────────────────────────

LATE.parse_er, LATE.render_er = (function()
    -- The relation ends, each with the composed kind it draws: a two-cell pair
    -- whose head stands at the box wall and whose tail stands one cell back along
    -- the run.
    local ER_ENDS = {
        { token = "||", kind = "bar-bar" },
        { token = "|o", kind = "bar-circle" },
        { token = "o|", kind = "bar-circle" },
        { token = "}o", kind = "foot-circle" },
        { token = "o{", kind = "foot-circle" },
        { token = "}|", kind = "foot-bar" },
        { token = "|{", kind = "foot-bar" },
    }

    -- The kind one end token draws, or `nil` for a token outside the table.
    local function er_end_kind(token)
        for _, one in ipairs(ER_ENDS) do
            if one.token == token then
                return one.kind
            end
        end
        return nil
    end

    -- Where an entity box stands in the node list, or `nil` for one no statement
    -- named.
    local function er_index_of(nodes, id)
        for index, one in ipairs(nodes) do
            if one.name == id then
                return index
            end
        end
        return nil
    end

    -- The node list with an entity box declared, its box carrying no rows until an
    -- attribute block or a mention gives it some.
    local function er_declare(nodes, id)
        if er_index_of(nodes, id) ~= nil then
            return nodes
        end
        nodes[#nodes + 1] = { name = id, label = id, shape = "", bar = "", rows = {} }
        return nodes
    end

    -- The node list with one attribute row appended to an entity box.
    local function er_add_row(nodes, id, text)
        er_declare(nodes, id)
        local rows = nodes[er_index_of(nodes, id)].rows
        rows[#rows + 1] = { kind = "text", text = text }
        return nodes
    end

    -- The tokens a statement carries: a run of blanks separates two of them.
    local function er_words(statement)
        local count = 0
        for _ in statement:gmatch("%S+") do
            count = count + 1
        end
        return count
    end

    -- The edge a relation statement declares: its two entities, the end kinds
    -- either side of its separator, whether the separator is dotted, and the label
    -- it trails. `nil` answers a statement that is no relation.
    local function er_relation_of(statement)
        local a, rest = statement:match("^([A-Za-z0-9_.%-]+)%s+(.+)$")
        if a == nil then
            return nil
        end
        local from_end = er_end_kind(rest:sub(1, 2))
        if from_end == nil then
            return nil
        end
        rest = rest:sub(3):match("^%s*(.*)$")
        local sep = rest:sub(1, 2)
        if sep ~= "--" and sep ~= ".." then
            return nil
        end
        rest = rest:sub(3):match("^%s*(.*)$")
        local to_end = er_end_kind(rest:sub(1, 2))
        if to_end == nil then
            return nil
        end
        rest = rest:sub(3)
        local space, tail = rest:match("^(%s+)(.*)$")
        if space == nil then
            return nil
        end
        local b, label = tail:match("^([A-Za-z0-9_.%-]+)%s*:%s*(.+)$")
        if b == nil then
            b = tail:match("^([A-Za-z0-9_.%-]+)$")
            label = ""
        end
        if b == nil then
            return nil
        end
        return {
            from = a,
            to = b,
            label = trim(label),
            dashed = sep == "..",
            from_end = from_end,
            to_end = to_end,
        }
    end

    -- The graph an er block declares: its entity boxes with one row per attribute
    -- written, its relations, and nothing else. Every reject names the statement as
    -- written, its physical line, and the family the header named.
    local function parse_er(content)
        local statements = statements_of(content)
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local header = statements[1].statement
        local header_line = statements[1].line
        local family = split_row(header, " ")[1]
        if family ~= "erDiagram" then
            error(string.format("  line %d: %s\n  why: unknown family", header_line, family), 0)
        end
        local nodes, edges = {}, {}
        local open = ""
        local open_line, open_text = 0, ""
        for index = 2, #statements do
            local statement = statements[index].statement
            local line = statements[index].line
            if open ~= "" then
                if statement == "}" then
                    open = ""
                elseif er_words(statement) < 2 then
                    error(string.format(
                        "  line %d: %s\n  why: an attribute names a type and a name",
                        line, statement
                    ), 0)
                else
                    er_add_row(nodes, open, statement)
                end
            elseif statement == "}" then
                error(string.format(
                    "  line %d: %s\n  why: no entity block to close",
                    line, statement
                ), 0)
            else
                local id = statement:match("^([A-Za-z0-9_.%-]+)%s*{$")
                if id ~= nil then
                    er_declare(nodes, id)
                    open = id
                    open_line = line
                    open_text = statement
                else
                    local relation = er_relation_of(statement)
                    if relation ~= nil then
                        if relation.from == relation.to then
                            error(string.format(
                                "  line %d: %s\n  why: the edge connects %s to itself",
                                line, statement, relation.from
                            ), 0)
                        end
                        er_declare(nodes, relation.from)
                        er_declare(nodes, relation.to)
                        edges[#edges + 1] = {
                            from = relation.from,
                            to = relation.to,
                            label = relation.label,
                            dashed = relation.dashed,
                            thick = false,
                            from_end = relation.from_end,
                            to_end = relation.to_end,
                        }
                    elseif er_words(statement) == 1 then
                        er_declare(nodes, statement)
                    else
                        error(string.format(
                            "  line %d: %s\n  why: not a recognizable %s statement",
                            line, statement, family
                        ), 0)
                    end
                end
            end
        end
        if open ~= "" then
            error(string.format(
                "  line %d: %s\n  why: entity block never closed",
                open_line, open_text
            ), 0)
        end
        if #nodes == 0 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared",
                header_line, header
            ), 0)
        end
        return { dir = "TB", state = false, nodes = nodes, edges = edges }
    end

    -- The card for an er block: the layered vertical card the graph draws at a
    -- channel depth of four — the rows a two-cell end at either side of one relation
    -- fills — every line held to the width when the drawing stands wider, and the
    -- verbatim source for a block this renderer does not accept.
    local function render_er(content, width)
        local ok, parsed = pcall(parse_er, content)
        if not ok then
            return fallback_card(content, width)
        end
        local rows = flow_rows_tb(parsed, false, 4)
        local out = {}
        for index, row in ipairs(rows) do
            out[index] = flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end

    return parse_er, render_er
end)()

-- ─── requirement ────────────────────────────────────────────────────────────

LATE.parse_requirement, LATE.render_requirement = (function()
    -- The box kinds the family draws, each the title its box carries.
    local REQUIREMENT_KINDS = {
        "requirement",
        "functionalRequirement",
        "interfaceRequirement",
        "performanceRequirement",
        "physicalRequirement",
        "designConstraint",
        "element",
    }

    -- The relation verbs a statement may name between its two ids.
    local REQUIREMENT_RELATIONS = {
        "contains",
        "copies",
        "derives",
        "refines",
        "satisfies",
        "traces",
        "verifies",
    }

    -- The node list with one field row appended to a box, the row drawn as written.
    local function requirement_add_row(nodes, id, text)
        for _, one in ipairs(nodes) do
            if one.name == id then
                one.rows[#one.rows + 1] = { kind = "text", text = text }
                return nodes
            end
        end
        return nodes
    end

    -- The graph a requirement block declares: its boxes — each titled with the kind
    -- it was declared as and carrying its name as the first row, then one row per
    -- field line as written — and its relations, which connect declared ids only.
    local function parse_requirement(content)
        local statements = statements_of(content)
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local header = statements[1].statement
        local header_line = statements[1].line
        local family = split_row(header, " ")[1]
        if family ~= "requirementDiagram" then
            error(string.format("  line %d: %s\n  why: unknown family", header_line, family), 0)
        end
        local nodes, relations = {}, {}
        local open = ""
        local open_line, open_text = 0, ""
        for index = 2, #statements do
            local statement = statements[index].statement
            local line = statements[index].line
            if open ~= "" then
                if statement == "}" then
                    open = ""
                else
                    requirement_add_row(nodes, open, statement)
                end
            elseif statement == "}" then
                error(string.format(
                    "  line %d: %s\n  why: no box to close",
                    line, statement
                ), 0)
            else
                local kind, name = statement:match("^([A-Za-z]+)%s+([A-Za-z0-9_.%-]+)%s*{$")
                if kind ~= nil and holds(REQUIREMENT_KINDS, kind) then
                    nodes[#nodes + 1] = {
                        name = name,
                        label = kind,
                        shape = "",
                        bar = "",
                        rows = { { kind = "text", text = name } },
                    }
                    open = name
                    open_line = line
                    open_text = statement
                elseif kind ~= nil then
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable %s statement",
                        line, statement, family
                    ), 0)
                else
                    local a, verb, b = statement:match(
                        "^([A-Za-z0-9_.%-]+)%s*%-%s*([A-Za-z]+)%s*%-%s*>%s*([A-Za-z0-9_.%-]+)$"
                    )
                    if a ~= nil and holds(REQUIREMENT_RELATIONS, verb) then
                        relations[#relations + 1] = {
                            from = a,
                            to = b,
                            line = line,
                            statement = statement,
                        }
                    else
                        error(string.format(
                            "  line %d: %s\n  why: not a recognizable %s statement",
                            line, statement, family
                        ), 0)
                    end
                end
            end
        end
        if open ~= "" then
            error(string.format(
                "  line %d: %s\n  why: box never closed",
                open_line, open_text
            ), 0)
        end
        if #nodes == 0 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared",
                header_line, header
            ), 0)
        end
        local ids = {}
        for _, one in ipairs(nodes) do
            ids[#ids + 1] = one.name
        end
        local edges = {}
        for _, one in ipairs(relations) do
            if not holds(ids, one.from) then
                error(string.format(
                    "  line %d: %s\n  why: the id %s is not declared",
                    one.line, one.statement, one.from
                ), 0)
            end
            if not holds(ids, one.to) then
                error(string.format(
                    "  line %d: %s\n  why: the id %s is not declared",
                    one.line, one.statement, one.to
                ), 0)
            end
            if one.from == one.to then
                error(string.format(
                    "  line %d: %s\n  why: the edge connects %s to itself",
                    one.line, one.statement, one.from
                ), 0)
            end
            edges[#edges + 1] = {
                from = one.from,
                to = one.to,
                label = "",
                dashed = false,
                thick = false,
                from_end = "none",
                to_end = "arrow",
            }
        end
        return { dir = "TB", state = false, nodes = nodes, edges = edges }
    end

    -- The card for a requirement block: the layered vertical card the graph draws,
    -- every line held to the width when the drawing stands wider, and the verbatim
    -- source for a block this renderer does not accept.
    local function render_requirement(content, width)
        local ok, parsed = pcall(parse_requirement, content)
        if not ok then
            return fallback_card(content, width)
        end
        local rows = flow_rows_tb(parsed, false)
        local out = {}
        for index, row in ipairs(rows) do
            out[index] = flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end

    return parse_requirement, render_requirement
end)()

-- ─── c4 ─────────────────────────────────────────────────────────────────────

LATE.parse_c4, LATE.render_c4 = (function()
    -- The box keywords the family draws.
    local C4_NODES = {
        "Person",
        "System",
        "SystemDb",
        "SystemQueue",
        "Container",
        "ContainerDb",
        "ContainerQueue",
    }

    -- The container keywords a boundary block opens with.
    local C4_BOUNDARIES = { "System_Boundary", "Enterprise_Boundary", "Container_Boundary" }

    -- The five headers the family reads.
    local C4_HEADERS = { "C4Context", "C4Container", "C4Component", "C4Dynamic", "C4Deployment" }

    -- The relation forms: the keywords and the ends and side anchors each names.
    local C4_RELATIONS = {
        { kw = "Rel", from_end = "none", to_end = "arrow", from_side = "", to_side = "" },
        { kw = "BiRel", from_end = "arrow", to_end = "arrow", from_side = "", to_side = "" },
        { kw = "Rel_R", from_end = "none", to_end = "arrow", from_side = "R", to_side = "" },
        { kw = "Rel_L", from_end = "none", to_end = "arrow", from_side = "L", to_side = "" },
        { kw = "Rel_B", from_end = "none", to_end = "arrow", from_side = "", to_side = "B" },
        { kw = "Rel_D", from_end = "none", to_end = "arrow", from_side = "", to_side = "B" },
    }

    -- A label as the card shows it: trimmed, and the quotes a quoted argument wraps
    -- stripped.
    local function c4_label(text)
        local written = trim(text)
        local span = cell_length(written)
        if span > 1 and written:sub(1, 1) == '"' and written:sub(-1) == '"' then
            return cell_slice(written, 2, span - 1)
        end
        return written
    end

    -- The arguments a call statement carries: split on the commas that stand
    -- outside its quotes, each trimmed. `nil` answers a statement that is no call.
    local function c4_args_of(statement)
        local kw, args = statement:match("^([A-Za-z_][A-Za-z0-9_]*)%s*%((.*)%)%s*$")
        if kw == nil then
            return nil
        end
        local out = {}
        local held = ""
        local quoted = false
        for _, ch in ipairs(clusters(args)) do
            if ch == '"' then
                quoted = not quoted
                held = held .. ch
            elseif ch == "," and not quoted then
                out[#out + 1] = trim(held)
                held = ""
            else
                held = held .. ch
            end
        end
        if held ~= "" or #out > 0 then
            out[#out + 1] = trim(held)
        end
        return { kw = kw, args = out }
    end

    -- The node record one C4 box statement declares, or `nil` for a statement that
    -- names no box this renderer draws. The box is titled with its alias and its
    -- rows carry the label, then the `tech` of a `Container` form, then the
    -- description — an argument the statement leaves out keeps its row out.
    local function c4_node_of(statement)
        local call = c4_args_of(statement)
        if call == nil then
            return nil
        end
        local kw = call.kw
        local base = kw
        if #kw >= 4 and kw:sub(-4) == "_Ext" then
            base = kw:sub(1, #kw - 4)
        end
        if not holds(C4_NODES, base) then
            return nil
        end
        local args = call.args
        if #args < 2 then
            return nil
        end
        local alias = c4_label(args[1])
        if alias == "" then
            return nil
        end
        local labelled = c4_label(args[2])
        local container = base:sub(1, 9) == "Container"
        local tech = ""
        if container and #args > 2 then
            tech = c4_label(args[3])
        end
        local desc = ""
        if container then
            if #args > 3 then
                desc = c4_label(args[4])
            end
        elseif #args > 2 then
            desc = c4_label(args[3])
        end
        local rows = {}
        for _, text in ipairs({ labelled, tech, desc }) do
            if text ~= "" then
                rows[#rows + 1] = { kind = "text", text = text }
            end
        end
        return { name = alias, label = alias, shape = "", bar = "", rows = rows }
    end

    -- The boundary header a statement opens: the alias and the label its title
    -- carries, or `nil` for a statement that opens no boundary.
    local function c4_boundary_of(statement)
        local trimmed = trim(statement)
        if trimmed:sub(-1) ~= "{" then
            return nil
        end
        local call = c4_args_of(trim(trimmed:sub(1, #trimmed - 1)))
        if call == nil then
            return nil
        end
        if not holds(C4_BOUNDARIES, call.kw) then
            return nil
        end
        local args = call.args
        if #args < 1 then
            return nil
        end
        local alias = c4_label(args[1])
        if alias == "" then
            return nil
        end
        local title = ""
        if #args > 1 then
            title = c4_label(args[2])
        end
        if title == "" then
            title = alias
        end
        return { id = alias, title = title }
    end

    -- The edge a `Rel` statement declares — the plain form, `BiRel` with its arrow
    -- at both ends, and the four directed variants with the side they name. The
    -- five-argument form's tech and description are accepted and ignored. `nil`
    -- answers a statement that declares no relation.
    local function c4_rel_of(statement)
        local call = c4_args_of(statement)
        if call == nil then
            return nil
        end
        local held = nil
        for _, one in ipairs(C4_RELATIONS) do
            if one.kw == call.kw then
                held = one
                break
            end
        end
        if held == nil then
            return nil
        end
        local args = call.args
        if #args < 3 then
            return { bad = true }
        end
        local from = c4_label(args[1])
        local to = c4_label(args[2])
        if from == "" or to == "" then
            return { bad = true }
        end
        return {
            from = from,
            to = to,
            label = c4_label(args[3]),
            from_end = held.from_end,
            to_end = held.to_end,
            from_side = held.from_side,
            to_side = held.to_side,
        }
    end

    -- One list's items, copied: a chain a record holds is never the chain a later
    -- `}` closes.
    local function c4_list_of(list)
        local out = {}
        for index, one in ipairs(list) do
            out[index] = one
        end
        return out
    end

    -- The id one relation end carries at a scope: the node's own id where its scope
    -- is that scope, and the child container's id where the node stands below it.
    local function c4_lifted(name, chain, depth)
        if #chain == depth then
            return name
        end
        return chain[depth + 1]
    end

    -- How deep the scope two chains share reaches: the count of leading boundary
    -- ids they have in common.
    local function c4_shared_depth(one, two)
        local most = math.min(#one, #two)
        local at = 0
        while at < most do
            if one[at + 1] ~= two[at + 1] then
                break
            end
            at = at + 1
        end
        return at
    end

    -- One scope's record: the boxes and containers it holds in declaration order,
    -- the edges it owns, and the records of the scopes nested inside it.
    local function c4_scope_of(key, clusters, boxes, edges)
        local own = {}
        for _, one in ipairs(boxes) do
            if table.concat(one.chain, "/") == key then
                own[#own + 1] = one
            end
        end
        local kids = {}
        for _, one in ipairs(clusters) do
            local head = c4_list_of(one.path)
            head[#head] = nil
            if table.concat(head, "/") == key then
                kids[#kids + 1] = one
            end
        end
        local shown = {}
        for _, one in ipairs(own) do
            shown[#shown + 1] = { order = one.order, node = one.node }
        end
        for _, one in ipairs(kids) do
            shown[#shown + 1] = {
                order = one.order,
                node = { name = one.id, label = one.title, shape = "", bar = "", rows = {} },
            }
        end
        table.sort(shown, function(a, b)
            return a.order < b.order
        end)
        local nodes = {}
        for index, one in ipairs(shown) do
            nodes[index] = one.node
        end
        local below = {}
        for _, one in ipairs(kids) do
            local sub = c4_scope_of(table.concat(one.path, "/"), clusters, boxes, edges)
            below[#below + 1] = {
                id = one.id,
                title = one.title,
                dir = "TB",
                state = false,
                nodes = sub.nodes,
                edges = sub.edges,
                clusters = sub.clusters,
            }
        end
        local mine = {}
        for _, one in ipairs(edges) do
            if table.concat(one.chain, "/") == key then
                mine[#mine + 1] = one.edge
            end
        end
        return { nodes = nodes, edges = mine, clusters = below }
    end

    -- The chain of boundary ids the box or boundary `name` stands in — the root's
    -- own boxes an empty chain, a box inside `b1/b2` the chain `b1 b2`, a boundary
    -- the chain of its parent scope. `nil` answers an id no statement declared.
    local function c4_chain_of(name, boxes, clusters, cluster_ids)
        for _, one in ipairs(boxes) do
            if one.node.name == name then
                return one.chain
            end
        end
        if holds(cluster_ids, name) then
            for _, one in ipairs(clusters) do
                if one.id == name then
                    local head = c4_list_of(one.path)
                    head[#head] = nil
                    return head
                end
            end
        end
        return nil
    end

    -- The graph a c4 block declares: its boxes with their rows, the boundaries they
    -- nest in, and the `Rel` edges, each drawn in the deepest scope that holds both
    -- of its ends.
    local function parse_c4(content)
        local statements = statements_of(content)
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local header = statements[1].statement
        local header_line = statements[1].line
        local family = split_row(header, " ")[1]
        if not holds(C4_HEADERS, family) then
            error(string.format("  line %d: %s\n  why: unknown family", header_line, family), 0)
        end
        local boxes, clusters, relations = {}, {}, {}
        local chain = {}
        local open_line, open_text = 0, ""
        local order = 0
        for index = 2, #statements do
            local statement = statements[index].statement
            local line = statements[index].line
            local boundary, node, rel = nil, nil, nil
            if statement == "}" then
                if #chain == 0 then
                    error(string.format(
                        "  line %d: %s\n  why: no boundary to close",
                        line, statement
                    ), 0)
                end
                chain[#chain] = nil
            elseif statement:sub(1, 6) ~= "title " then
                boundary = c4_boundary_of(statement)
                if boundary == nil then
                    node = c4_node_of(statement)
                end
                if boundary == nil and node == nil then
                    rel = c4_rel_of(statement)
                end
            end
            if boundary ~= nil then
                local path = c4_list_of(chain)
                path[#path + 1] = boundary.id
                clusters[#clusters + 1] = {
                    id = boundary.id,
                    title = boundary.title,
                    path = c4_list_of(path),
                    order = order,
                }
                order = order + 1
                chain = path
                open_line = line
                open_text = statement
            elseif node ~= nil then
                boxes[#boxes + 1] = { chain = c4_list_of(chain), order = order, node = node }
                order = order + 1
            elseif rel ~= nil then
                if rel.bad then
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable %s statement",
                        line, statement, family
                    ), 0)
                end
                relations[#relations + 1] = {
                    from = rel.from,
                    to = rel.to,
                    label = rel.label,
                    from_end = rel.from_end,
                    to_end = rel.to_end,
                    from_side = rel.from_side,
                    to_side = rel.to_side,
                    line = line,
                    statement = statement,
                }
            elseif statement ~= "}" and statement:sub(1, 6) ~= "title " then
                error(string.format(
                    "  line %d: %s\n  why: not a recognizable %s statement",
                    line, statement, family
                ), 0)
            end
        end
        if #chain > 0 then
            error(string.format(
                "  line %d: %s\n  why: boundary never closed",
                open_line, open_text
            ), 0)
        end
        local cluster_ids = {}
        for _, one in ipairs(clusters) do
            cluster_ids[#cluster_ids + 1] = one.id
        end
        local edges = {}
        for _, one in ipairs(relations) do
            local from_chain = c4_chain_of(one.from, boxes, clusters, cluster_ids)
            local to_chain = c4_chain_of(one.to, boxes, clusters, cluster_ids)
            if from_chain == nil then
                error(string.format(
                    "  line %d: %s\n  why: the id %s is not declared",
                    one.line, one.statement, one.from
                ), 0)
            end
            if to_chain == nil then
                error(string.format(
                    "  line %d: %s\n  why: the id %s is not declared",
                    one.line, one.statement, one.to
                ), 0)
            end
            if one.from == one.to then
                error(string.format(
                    "  line %d: %s\n  why: the edge connects %s to itself",
                    one.line, one.statement, one.from
                ), 0)
            end
            local shared = c4_shared_depth(from_chain, to_chain)
            local head = {}
            for at = 1, shared do
                head[at] = from_chain[at]
            end
            edges[#edges + 1] = {
                chain = head,
                edge = {
                    from = c4_lifted(one.from, from_chain, shared),
                    to = c4_lifted(one.to, to_chain, shared),
                    label = one.label,
                    dashed = false,
                    thick = false,
                    from_end = one.from_end,
                    to_end = one.to_end,
                    from_side = one.from_side,
                    to_side = one.to_side,
                },
            }
        end
        local root = c4_scope_of("", clusters, boxes, edges)
        if #root.nodes == 0 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared",
                header_line, header
            ), 0)
        end
        return {
            dir = "TB",
            state = false,
            nodes = root.nodes,
            edges = root.edges,
            clusters = root.clusters,
        }
    end

    -- The card for a c4 block: the container cards baked, the layered vertical card
    -- the graph draws, every line held to the width when the drawing stands wider,
    -- and the verbatim source for a block this renderer does not accept.
    local function render_c4(content, width)
        local ok, parsed = pcall(parse_c4, content)
        if not ok then
            return fallback_card(content, width)
        end
        local graph = flow_cluster_cards(parsed, width)
        local rows = flow_rows_tb(graph, false)
        local out = {}
        for index, row in ipairs(rows) do
            out[index] = flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end

    return parse_c4, render_c4
end)()

-- ─── pie ────────────────────────────────────────────────────────────────────

LATE.parse_pie, LATE.render_pie = (function()
    -- The narrowest bar track a row draws once its track, its name and its numbers
    -- all fit, and the cells every row spends outside its track, its label and its
    -- numbers: the two brackets and the two single spaces.
    local PIE_TRACK_MIN = 8
    local PIE_ROW_FIXED = 4

    -- The statements of a pie block: trimmed, the `%%` comments and the blanks
    -- dropped. A pie row is one line, so nothing is split further, and each
    -- statement keeps the 1-based physical line it was written on.
    local function pie_statements_of(content)
        local body = strip_frontmatter(content)
        local dropped = #lines_of(content) - #lines_of(body)
        local out = {}
        for index, line in ipairs(lines_of(body)) do
            local statement = trim(line)
            if statement ~= "" and statement:sub(1, 2) ~= "%%" then
                out[#out + 1] = { line = index + dropped, statement = statement }
            end
        end
        return out
    end

    -- The title a header declares, `""` for a bare `pie`. `nil` answers a header
    -- this renderer does not accept — `pie showData`, styling, or any other word
    -- after the family keyword.
    local function pie_title_of(header)
        if header:sub(1, 3) ~= "pie" then
            return nil
        end
        local rest = header:sub(4)
        if rest == "" then
            return ""
        end
        local tail = rest:match("^%s+title(.*)$")
        if tail == nil then
            return nil
        end
        if tail == "" then
            return ""
        end
        local _, text = tail:match("^(%s+)(.*)$")
        if text == nil then
            return nil
        end
        return trim(text)
    end

    -- The value a pie row names, read from the text after its colon, or `nil` for a
    -- text that is no number.
    local function pie_value_of(text)
        local value = text:match("^%s*:%s*(%-?%d+%.%d+)$")
        if value == nil then
            value = text:match("^%s*:%s*(%-?%d+)$")
        end
        return value
    end

    -- One row: the label it names and the value it carries, or the reason the line
    -- names no row. A line with no colon, an empty label, or a value that is not a
    -- number names no row, and so does a value below zero.
    local function pie_row_of(statement)
        local label, value = nil, nil
        if statement:sub(1, 1) == '"' then
            local close = statement:find('"', 2, true)
            if close ~= nil then
                value = pie_value_of(statement:sub(close + 1))
                if value ~= nil then
                    label = statement:sub(1, close)
                end
            end
        end
        if label == nil then
            for at = 1, #statement - 1 do
                local held = pie_value_of(statement:sub(at + 1))
                if held ~= nil then
                    label = statement:sub(1, at)
                    value = held
                    break
                end
            end
        end
        if label == nil then
            return { why = "not a pie row" }
        end
        local written = trim(label)
        local span = cell_length(written)
        local quoted = span > 1 and written:sub(1, 1) == '"' and written:sub(-1) == '"'
        local text = written
        if quoted then
            if span > 2 then
                text = trim(cell_slice(written, 2, span - 1))
            else
                text = ""
            end
        end
        if text == "" then
            return { why = "the label is empty" }
        end
        local number = tonumber(value)
        if number == nil then
            return { why = "the value is not a number" }
        end
        if number < 0 then
            return { why = "the value is negative" }
        end
        return { label = text, value = number, text = value }
    end

    -- The chart a pie block declares: its title and its rows in source order. A
    -- block this renderer does not accept throws, carrying the line it rejected and
    -- the reason.
    local function parse_pie(content)
        local statements = pie_statements_of(content)
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local header = statements[1].statement
        local header_line = statements[1].line
        local title = pie_title_of(header)
        if title == nil then
            error(string.format("  line %d: %s\n  why: not a pie header", header_line, header), 0)
        end
        local rows = {}
        for index = 2, #statements do
            local row = pie_row_of(statements[index].statement)
            if row.why ~= nil then
                error(string.format(
                    "  line %d: %s\n  why: %s",
                    statements[index].line, statements[index].statement, row.why
                ), 0)
            end
            rows[#rows + 1] = row
        end
        if #rows == 0 then
            error(string.format(
                "  line %d: %s\n  why: no rows declared",
                header_line, header
            ), 0)
        end
        return { title = title, rows = rows }
    end

    -- One glyph repeated `count` times.
    local function pie_run(ch, count)
        local out = {}
        for index = 1, count do
            out[index] = ch
        end
        return table.concat(out)
    end

    -- The percent a row holds of the sum, floored, so the drawn shares never add
    -- past a hundred.
    local function pie_pct(row, sum)
        if sum <= 0 then
            return 0
        end
        return math.floor((row.value * 100) / sum)
    end

    -- The percent in its parentheses: the widest form of a row's derived share.
    local function pie_tail(row, sum)
        return string.format(" (%d%%)", pie_pct(row, sum))
    end

    -- The numbers a row spends: the value as written and its percent of the sum.
    local function pie_numbers(row, sum)
        return row.text .. pie_tail(row, sum)
    end

    -- The numbers cut to the cells a card has left. The percent is derived from the
    -- values, so it yields before the value as written does.
    local function pie_numbers_cut(row, sum, budget)
        local text = row.text
        local tail = pie_tail(row, sum)
        local pct = string.format("%d", pie_pct(row, sum))
        if cell_length(text) + cell_length(tail) <= budget then
            return text .. tail
        end
        local shown = label_cut(text, budget)
        for _, form in ipairs({ tail, "(" .. pct .. "%)", pct .. "%" }) do
            local room = budget - cell_length(form)
            if room >= 1 and cell_length(text) > room then
                shown = label_cut(text, room) .. form
                break
            end
        end
        return shown
    end

    -- The track one value fills: `▮` for every whole cell of its share, the rest of
    -- the track blank.
    local function pie_track(row, sum, cells)
        local filled = 0
        if sum > 0 then
            filled = math.floor((cells * row.value) / sum)
        end
        return pie_run("▮", filled) .. pie_run(" ", cells - filled)
    end

    -- One drawn bar row: the bracketed track, the label, and the numbers.
    local function pie_bar(row, sum, label, number, cells)
        return "[" .. pie_track(row, sum, cells) .. "] " .. label .. " " .. number
    end

    -- A row too narrow for a track, a name and a number: the picture survives
    -- longest, so the track takes what the name and the value's one cut cell leave.
    local function pie_line_tiny(row, sum, width)
        local track = width - PIE_ROW_FIXED - 2
        if track >= 1 then
            return pie_bar(row, sum, "…", "…", track)
        end
        local written = row.label
        if width >= 3 then
            return label_cut(written, width - 2) .. " …"
        end
        return label_cut(written, width)
    end

    -- One bar row at this width: the track takes what the label and the numbers
    -- leave, never less than the minimum, and a card too narrow for all three
    -- degrades its parts instead of drawing past the width it was given.
    local function pie_line(row, sum, width)
        local written = row.label
        local number = pie_numbers(row, sum)
        local room = width - cell_length(written) - cell_length(number) - PIE_ROW_FIXED
        if room >= PIE_TRACK_MIN then
            return pie_bar(row, sum, written, number, room)
        end
        local available = width - PIE_TRACK_MIN - PIE_ROW_FIXED
        if available < 2 then
            return pie_line_tiny(row, sum, width)
        end
        local label, shown
        if available > cell_length(written) then
            label = written
            shown = pie_numbers_cut(row, sum, available - cell_length(written))
        else
            local budget = math.max(available - (cell_length(pie_tail(row, sum)) + 1), 1)
            label = label_cut(written, math.min(budget, cell_length(written)))
            local left = available - cell_length(label)
            if cell_length(number) <= left then
                shown = number
            else
                shown = pie_numbers_cut(row, sum, left)
            end
        end
        local track = width - PIE_ROW_FIXED - cell_length(label) - cell_length(shown)
        return pie_bar(row, sum, label, shown, math.max(track, PIE_TRACK_MIN))
    end

    -- The card for a pie block: the title line when the header declares one, then
    -- one bar row per entry in source order, each scaled to the value sum.
    local function render_pie(content, width)
        local ok, parsed = pcall(parse_pie, content)
        if not ok then
            return fallback_card(content, width)
        end
        local rows = parsed.rows
        local sum = 0
        for _, row in ipairs(rows) do
            sum = sum + row.value
        end
        local bars = {}
        for index, row in ipairs(rows) do
            bars[index] = pie_line(row, sum, width)
        end
        local title = parsed.title
        if title == "" then
            return table.concat(bars, "\n")
        end
        local prefix = "Title: "
        local room = width - cell_length(prefix)
        local line
        if room >= 1 then
            line = prefix .. label_cut(title, room)
        else
            line = label_cut(title, width)
        end
        local out = { line }
        for _, bar in ipairs(bars) do
            out[#out + 1] = bar
        end
        return table.concat(out, "\n")
    end

    return parse_pie, render_pie
end)()

-- ─── sequence ───────────────────────────────────────────────────────────────

LATE.parse_sequence, LATE.render_sequence = (function()
    -- The cells two participant boxes keep between them once the lanes have
    -- compacted, and the pitch two lanes stand at while the card can still spend
    -- it.
    local SEQ_GUTTER = 1
    local SEQ_SPACING = 12

    -- The cells a box keeps either side of its label: two while the card can pay
    -- for them, and one on the tight rung.
    local SEQ_PADDING = 2
    local SEQ_PADDING_TIGHT = 1

    -- A list's items, copied: a plan's walls are the walls open when it was made,
    -- never the walls a later frame widens.
    local function seq_list_of(list)
        local out = {}
        for index, one in ipairs(list) do
            out[index] = one
        end
        return out
    end

    -- A list without its repeated items, in first-seen order.
    local function seq_uniq(list)
        local out = {}
        for _, one in ipairs(list) do
            if not holds(out, one) then
                out[#out + 1] = one
            end
        end
        return out
    end

    -- The reject every sequence reader shares: the statement as written, its
    -- physical line, and the reason.
    local function seq_error(line, statement, why)
        error(string.format("  line %d: %s\n  why: %s", line, statement, why), 0)
    end

    -- The name a block may write for a participant or a message end, read from the
    -- start of `text`: it starts with a letter, a digit or `_` and never ends with
    -- `-`. The answer is the longest such name and the text after it, or `nil` for
    -- a text that opens no name.
    local function seq_id_at(text)
        if text:sub(1, 1):match("[A-Za-z0-9_]") == nil then
            return nil
        end
        local best = 1
        local at = 2
        while at <= #text and text:sub(at, at):match("[A-Za-z0-9_.%-]") ~= nil do
            if text:sub(at, at):match("[A-Za-z0-9_.]") ~= nil then
                best = at
            end
            at = at + 1
        end
        return text:sub(1, best), text:sub(best + 1)
    end

    -- The first of `words` that opens `statement`, with the text after the blank
    -- that follows it. A word opens a statement only when a blank or the end of the
    -- line stands after it, so `participant` is not the frame form `par`.
    local function seq_word_of(statement, words)
        for _, word in ipairs(words) do
            if statement:sub(1, #word) == word then
                local rest = statement:sub(#word + 1)
                if rest == "" or rest:match("^%s") ~= nil then
                    return word, rest
                end
            end
        end
        return nil, nil
    end

    -- The same, for the forms whose keyword is always followed by more text.
    local function seq_head_of(statement, words)
        for _, word in ipairs(words) do
            if statement:sub(1, #word) == word then
                local tail = statement:sub(#word + 1):match("^%s+(.*)$")
                if tail ~= nil then
                    return word, tail
                end
            end
        end
        return nil, nil
    end

    -- One participant declaration: the id it names, the label it shows, and whether
    -- the block wrote it as an `actor`. `nil` answers a statement that declares no
    -- participant.
    local function seq_participant_of(statement)
        local keyword, rest = seq_head_of(statement, { "participant", "actor" })
        if keyword == nil then
            return nil
        end
        local id, tail = seq_id_at(rest)
        if id == nil then
            return nil
        end
        local alias = ""
        if tail ~= "" then
            local held = tail:match("^%s+as%s+(.+)$")
            if held == nil then
                return nil
            end
            alias = trim(held)
        end
        if alias == "" then
            alias = id
        end
        return { id = id, label = alias, actor = keyword == "actor" }
    end

    -- One message: its two ends, the arrow the block wrote, its text, and the
    -- activation suffix that rides the arrow. `nil` answers a statement that names
    -- no message.
    local function seq_message_of(statement)
        local from, rest = seq_id_at(statement)
        if from == nil then
            return nil
        end
        local arrow = nil
        for _, token in ipairs({ "-->>", "-->", "->>", "->" }) do
            if rest:sub(1, #token) == token then
                arrow = token
                break
            end
        end
        if arrow == nil then
            return nil
        end
        rest = rest:sub(#arrow + 1)
        local active = ""
        if rest:sub(1, 1) == "+" or rest:sub(1, 1) == "-" then
            active = rest:sub(1, 1)
            rest = rest:sub(2)
        end
        local to, tail = seq_id_at(rest)
        if to == nil then
            return nil
        end
        local text = ""
        if tail ~= "" then
            local held = tail:match("^:%s*(.*)$")
            if held == nil then
                return nil
            end
            text = trim(held)
        end
        return {
            from = from,
            to = to,
            text = text,
            dashed = arrow:sub(1, 2) == "--",
            filled = arrow:sub(-2) == ">>",
            to_active = active == "+",
            from_deactivate = active == "-",
        }
    end

    -- One participant lifecycle statement: its word, the id it names, and the
    -- `participant`/`actor` keyword `create` and `destroy` may carry. `nil` answers a
    -- statement that declares or ends no participant.
    local function seq_life_of(statement)
        local word, rest = seq_head_of(statement, { "activate", "deactivate", "create", "destroy" })
        if word == nil then
            return nil
        end
        local function whole_id(text)
            local held, tail = seq_id_at(text)
            if held == nil or tail ~= "" then
                return nil
            end
            return held
        end
        local kw, id = "", nil
        local head, tail = seq_head_of(rest, { "participant", "actor" })
        if head ~= nil then
            local held = whole_id(tail)
            if held ~= nil then
                kw = head
                id = held
            end
        end
        if id == nil then
            id = whole_id(rest)
        end
        if id == nil then
            return nil
        end
        if kw ~= "" and word ~= "create" and word ~= "destroy" then
            return nil
        end
        return { kind = word, id = id, kw = kw }
    end

    -- One note: the form the block wrote, the lanes it names, and its text. `nil`
    -- answers a statement that names no note.
    local function seq_note_of(statement)
        local over = statement:match("^note%s+over%s+(.*)$")
        if over ~= nil then
            local first, tail = seq_id_at(over)
            if first ~= nil then
                local other, after = nil, tail
                local comma = tail:match("^%s*,%s*(.*)$")
                if comma ~= nil then
                    local held, leftover = seq_id_at(comma)
                    if held ~= nil then
                        other = held
                        after = leftover
                    end
                end
                local text = after:match("^%s*:%s*(.*)$")
                if text ~= nil then
                    local lanes = { first }
                    if other ~= nil then
                        lanes[2] = other
                    end
                    return { kind = "over", lanes = lanes, text = trim(text) }
                end
            end
        end
        local side, rest = nil, nil
        local after_note = statement:match("^note%s+(.*)$")
        if after_note ~= nil then
            local word, after = seq_head_of(after_note, { "left", "right" })
            if word ~= nil then
                local tail = after:match("^of%s+(.*)$")
                if tail ~= nil then
                    side = word
                    rest = tail
                end
            end
        end
        if side == nil then
            return nil
        end
        local name, tail = seq_id_at(rest)
        if name == nil then
            return nil
        end
        local text = tail:match("^%s*:%s*(.*)$")
        if text == nil then
            return nil
        end
        return { kind = side, lanes = { name }, text = trim(text) }
    end

    -- One frame header: the form the block opened and the text it wrote. `rect`'s
    -- argument names a colour, and this renderer has no colour channel, so a `rgb`
    -- or `rgba` call is read and dropped.
    local function seq_frame_of(statement)
        local form, rest = seq_word_of(statement, { "alt", "opt", "loop", "par", "break", "rect" })
        if form == nil then
            return nil
        end
        local written = trim(rest)
        local text = written
        if form == "rect" and written:sub(1, 3) == "rgb" then
            text = ""
        end
        return { form = form, text = text }
    end

    -- One branch divider inside a frame: the word the block wrote and the text
    -- beside it. `nil` answers a statement that divides no branch.
    local function seq_divider_of(statement)
        local word, rest = seq_word_of(statement, { "else", "and" })
        if word == nil then
            return nil
        end
        return { word = word, text = trim(rest) }
    end

    -- The label a frame's top wall carries: the form and its text. `rect` writes no
    -- keyword on its wall, so a `rect` carries its text alone.
    local function seq_frame_label(form, text)
        if form == "rect" then
            return text
        end
        if text == "" then
            return form
        end
        return form .. ": " .. text
    end

    -- The label a branch divider carries: the branch word and its text.
    local function seq_branch_label(word, text)
        if text == "" then
            return word
        end
        return word .. ": " .. text
    end

    -- Whether the block already named this participant.
    local function seq_known(participants, id)
        for _, one in ipairs(participants) do
            if one.id == id then
                return true
            end
        end
        return false
    end

    -- The activation bar a lane holds open, or `nil` for a lane that holds none.
    local function seq_active_of(active, id)
        for _, bar in ipairs(active) do
            if bar.id == id then
                return bar
            end
        end
        return nil
    end

    -- The open activations without the bar a lane closes.
    local function seq_active_without(active, id)
        local out = {}
        for _, bar in ipairs(active) do
            if bar.id ~= id then
                out[#out + 1] = bar
            end
        end
        return out
    end

    -- Every frame open at a member's row claims that member's lanes, so an
    -- enclosing frame's wall spans its nested frames' members too.
    local function seq_frame_claim(body, open, lanes)
        for _, frame in ipairs(open) do
            local entry = body[frame.at + 1]
            entry.lanes = seq_uniq(joined(entry.lanes, lanes))
        end
    end

    -- One lifecycle statement read into the diagram being built: a `create`
    -- declares a lane whose box rides the first row that names it, `destroy` ends
    -- a lifeline, and `activate`/`deactivate` open and close a bar on their own
    -- rows.
    local function seq_read_life(state, entry, life)
        local statement = entry.statement
        local line = entry.line
        local name = life.id
        local kind = life.kind
        local known = seq_known(state.participants, name)
        if kind == "create" then
            if known then
                seq_error(line, statement, "participant already declared")
            end
            if holds(state.dead, name) then
                seq_error(line, statement, "participant already destroyed")
            end
            state.participants[#state.participants + 1] = {
                id = name,
                label = name,
                actor = life.kw == "actor",
                created = true,
            }
            state.body[#state.body + 1] = { kind = "create", id = name }
            return
        end
        if holds(state.dead, name) then
            seq_error(line, statement, "participant already destroyed")
        end
        if kind == "activate" then
            if seq_active_of(state.active, name) ~= nil then
                seq_error(line, statement, "activation already open")
            end
            state.active[#state.active + 1] = { id = name, line = line, text = statement }
        end
        if kind == "deactivate" then
            if seq_active_of(state.active, name) == nil then
                seq_error(line, statement, "no activation to close")
            end
            state.active = seq_active_without(state.active, name)
        end
        if not known then
            state.participants[#state.participants + 1] = { id = name, label = name, actor = false }
        end
        if kind == "destroy" then
            state.dead[#state.dead + 1] = name
        end
        state.body[#state.body + 1] = { kind = kind, id = name }
    end

    -- One message read into the diagram being built: its activation suffix opens or
    -- closes a bar, both ends join the participant list, and an `autonumber` block
    -- prefixes its text with the running number.
    local function seq_read_message(state, entry, message)
        local statement = entry.statement
        local line = entry.line
        for _, name in ipairs({ message.from, message.to }) do
            if holds(state.dead, name) then
                seq_error(line, statement, "participant already destroyed")
            end
        end
        if message.to_active then
            if seq_active_of(state.active, message.to) ~= nil then
                seq_error(line, statement, "activation already open")
            end
            state.active[#state.active + 1] = { id = message.to, line = line, text = statement }
        end
        if message.from_deactivate then
            if seq_active_of(state.active, message.from) == nil then
                seq_error(line, statement, "no activation to close")
            end
            state.active = seq_active_without(state.active, message.from)
        end
        for _, name in ipairs({ message.from, message.to }) do
            if not seq_known(state.participants, name) then
                state.participants[#state.participants + 1] = {
                    id = name,
                    label = name,
                    actor = false,
                }
            end
        end
        local written = copy_of(message)
        if state.numbering then
            written.text = string.format("%d. %s", state.number, message.text)
            state.number = state.number + 1
        end
        state.messages[#state.messages + 1] = written
        state.body[#state.body + 1] = { kind = "message", message = written }
        seq_frame_claim(state.body, state.open, { written.from, written.to })
    end

    -- One statement read into the diagram being built. Every reader the family
    -- knows runs in turn, and the first that claims the line answers it; a line no
    -- reader claims rejects the block under the declared family.
    local function seq_read(state, entry)
        local statement = entry.statement
        local line = entry.line
        local declared = seq_participant_of(statement)
        if declared ~= nil then
            if not seq_known(state.participants, declared.id) then
                state.participants[#state.participants + 1] = declared
            end
            return
        end
        if statement == "autonumber" then
            state.numbering = true
            return
        end
        local frame = seq_frame_of(statement)
        if frame ~= nil then
            state.body[#state.body + 1] = {
                kind = "frame_top",
                label = seq_frame_label(frame.form, frame.text),
                lanes = {},
            }
            state.open[#state.open + 1] = {
                form = frame.form,
                at = #state.body - 1,
                line = line,
                text = statement,
            }
            return
        end
        if statement == "end" then
            if #state.open == 0 then
                seq_error(line, statement, "no frame is open here")
            end
            state.open[#state.open] = nil
            state.body[#state.body + 1] = { kind = "frame_bottom" }
            return
        end
        local divider = seq_divider_of(statement)
        if divider ~= nil then
            if #state.open == 0 then
                seq_error(line, statement, "no frame is open here")
            end
            local form = state.open[#state.open].form
            local paired = (divider.word == "else" and form == "alt")
                or (divider.word == "and" and form == "par")
            if not paired then
                seq_error(line, statement, "no " .. form .. " frame is open here")
            end
            state.body[#state.body + 1] = {
                kind = "frame_div",
                label = seq_branch_label(divider.word, divider.text),
            }
            return
        end
        local life = seq_life_of(statement)
        if life ~= nil then
            seq_read_life(state, entry, life)
            return
        end
        local note = seq_note_of(statement)
        if note ~= nil then
            for _, name in ipairs(note.lanes) do
                if not seq_known(state.participants, name) then
                    state.participants[#state.participants + 1] = {
                        id = name,
                        label = name,
                        actor = false,
                    }
                end
            end
            state.body[#state.body + 1] = { kind = "note", note = note }
            seq_frame_claim(state.body, state.open, note.lanes)
            return
        end
        local message = seq_message_of(statement)
        if message == nil then
            seq_error(line, statement, "not a recognizable sequence statement")
        end
        seq_read_message(state, entry, message)
    end

    -- The diagram a sequence block declares: its participants in first-seen order,
    -- its messages in source order, and the body a card draws. A block this renderer
    -- does not accept throws, carrying the statement it rejected (or, where the
    -- cause is a bar or frame left open, the line and statement that opened it) and
    -- the reason.
    local function parse_sequence(content)
        local statements = statements_of(content)
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local head = statements[1].statement
        local head_line = statements[1].line
        if head ~= "sequenceDiagram" and head ~= "sequence" then
            error(string.format("  line %d: %s\n  why: unknown family", head_line, head), 0)
        end
        local state = {
            participants = {},
            messages = {},
            body = {},
            open = {},
            active = {},
            dead = {},
            numbering = false,
            number = 1,
        }
        for index = 2, #statements do
            seq_read(state, statements[index])
        end
        if #state.open > 0 then
            local frame = state.open[#state.open]
            seq_error(frame.line, frame.text, frame.form .. " frame never closed")
        end
        if #state.active > 0 then
            local bar = state.active[1]
            seq_error(bar.line, bar.text, "activation never closed")
        end
        if #state.participants == 0 then
            seq_error(head_line, head, "no participants declared")
        end
        -- A created participant's box stands on the row of the message that first
        -- names it. A created participant no message names still draws: its box
        -- stands on the `create` row itself.
        local anchors = {}
        for _, participant in ipairs(state.participants) do
            if participant.created then
                local anchored = false
                for _, one in ipairs(state.messages) do
                    if one.from == participant.id or one.to == participant.id then
                        anchored = true
                        break
                    end
                end
                anchors[participant.id] = anchored
            end
        end
        for _, entry in ipairs(state.body) do
            if entry.kind == "create" then
                entry.anchored = anchors[entry.id] or false
            end
        end
        return {
            participants = state.participants,
            messages = state.messages,
            body = state.body,
        }
    end

    -- ─── lanes ──────────────────────────────────────────────────────────────

    -- A participant box: the label with its padding either side, and the cells
    -- between its lifeline (the label's middle) and either border.
    local function seq_reach(label, padding)
        local span = cell_length(label)
        local box = span + 2 * padding
        local left = padding + math.floor((span - 1) / 2)
        return { left = left, right = box - 1 - left }
    end

    -- The pitch between two neighbouring lanes: the room their boxes need plus the
    -- gutter, or the comfortable pitch while the card can pay for it.
    local function seq_pitches(labels, comfortable, padding)
        local pitches = {}
        for index = 1, #labels - 1 do
            local here = seq_reach(labels[index], padding)
            local next_one = seq_reach(labels[index + 1], padding)
            local floor = here.right + 1 + SEQ_GUTTER + next_one.left
            local pitch = floor
            if comfortable then
                pitch = math.max(SEQ_SPACING, floor)
            end
            pitches[#pitches + 1] = pitch
        end
        return pitches
    end

    -- Lane x: the first box's label centre, then one pitch per neighbour.
    local function seq_centers(labels, comfortable, padding)
        local centers = { seq_reach(labels[1], padding).left }
        for _, pitch in ipairs(seq_pitches(labels, comfortable, padding)) do
            centers[#centers + 1] = centers[#centers] + pitch
        end
        return centers
    end

    -- The row a lane set occupies: the last box's right border plus the cell after
    -- it.
    local function seq_span(labels, centers, padding)
        return centers[#centers] + seq_reach(labels[#labels], padding).right + 1
    end

    -- A lane set as the card draws it: the labels it shows, the column each is
    -- centred on, the row they occupy, and the padding their boxes keep.
    local function seq_lane_set(labels, centers, padding)
        return {
            labels = labels,
            centers = centers,
            span = seq_span(labels, centers, padding),
            padding = padding,
        }
    end

    -- A message text cut to the cells it may cross, or `""` when the row has none.
    local function seq_text_cut(text, budget)
        if budget < 2 then
            return ""
        end
        return label_cut(text, budget)
    end

    -- The label a tight box shows: the name's first cell.
    local function seq_tight_labels(labels)
        local out = {}
        for index, label in ipairs(labels) do
            out[index] = cell_slice(label, 1, 1)
        end
        return out
    end

    -- The lanes a shared label budget buys: every label cut to it, then the compact
    -- spacing that cut allows.
    local function seq_lanes_at(labels, budget, padding)
        local cut = {}
        for index, label in ipairs(labels) do
            cut[index] = label_cut(label, budget)
        end
        return seq_lane_set(cut, seq_centers(cut, false, padding), padding)
    end

    -- The lanes for a card of this width, degraded in order: comfortable spacing,
    -- then the compact one, then a shared label budget cut with `…` down to two
    -- cells, and finally the tight rung that spends the padding too.
    local function seq_lanes(labels, width)
        for _, comfortable in ipairs({ true, false }) do
            local lanes = seq_lane_set(labels, seq_centers(labels, comfortable, SEQ_PADDING), SEQ_PADDING)
            if lanes.span <= width then
                return lanes
            end
        end
        local longest = 0
        for _, label in ipairs(labels) do
            longest = math.max(longest, cell_length(label))
        end
        local budget = math.max(math.min(longest, width), 2)
        while budget > 2 do
            local lanes = seq_lanes_at(labels, budget, SEQ_PADDING)
            if lanes.span <= width then
                return lanes
            end
            budget = budget - 1
        end
        local compact = seq_lanes_at(labels, 2, SEQ_PADDING)
        if compact.span <= width then
            return compact
        end
        local tight = seq_tight_labels(labels)
        return seq_lane_set(tight, seq_centers(tight, false, SEQ_PADDING_TIGHT), SEQ_PADDING_TIGHT)
    end

    -- The lane order: the first message's sender sits leftmost and the rest keep the
    -- order the block first named them, so the first arrow is never drawn backwards.
    local function seq_ordered(participants, messages)
        if #messages == 0 then
            return participants
        end
        local lead = messages[1].from
        local out = {}
        for _, one in ipairs(participants) do
            if one.id == lead then
                out[#out + 1] = one
            end
        end
        for _, one in ipairs(participants) do
            if one.id ~= lead then
                out[#out + 1] = one
            end
        end
        return out
    end

    -- The label each box shows: an `actor` declaration carries the one-cell `☺` face
    -- before its name.
    local function seq_labels(participants)
        local out = {}
        for index, one in ipairs(participants) do
            if one.actor then
                out[index] = "☺ " .. one.label
            else
                out[index] = one.label
            end
        end
        return out
    end

    -- The lane index each participant id answers.
    local function seq_lane_of(participants)
        local lane_of = {}
        for index, one in ipairs(participants) do
            lane_of[one.id] = index - 1
        end
        return lane_of
    end

    -- ─── life ───────────────────────────────────────────────────────────────

    -- The rows an entry takes: a message between two lanes draws its text row and
    -- the shaft row below it, a message into its own lane draws its loop on one row,
    -- and every other entry draws one row.
    local function seq_entry_height(item)
        local kind = item.kind
        if kind == "create" then
            if item.anchored then
                return 0
            end
            return 2
        end
        if kind ~= "message" then
            return 1
        end
        if item.message.from == item.message.to then
            return 1
        end
        return 2
    end

    -- The row each body entry starts on, counted from the first row under the boxes.
    local function seq_body_rows(body)
        local row = 1
        local rows = {}
        for index, item in ipairs(body) do
            rows[index] = row
            row = row + seq_entry_height(item)
        end
        return rows
    end

    -- The activation bars a body opens: one span per activation that a later
    -- deactivation closes.
    local function seq_activation_spans(body, lane_of)
        local rows = seq_body_rows(body)
        local live = {}
        local spans = {}
        for index, item in ipairs(body) do
            local kind = item.kind
            local row = rows[index]
            if kind == "activate" then
                live[item.id] = { lane = lane_of[item.id], top = row }
            elseif kind == "deactivate" then
                local opened = live[item.id]
                if opened ~= nil then
                    spans[#spans + 1] = { lane = opened.lane, top = opened.top, bottom = row }
                    live[item.id] = nil
                end
            elseif kind == "message" then
                local message = item.message
                if message.to_active then
                    live[message.to] = { lane = lane_of[message.to], top = row + 1 }
                end
                if message.from_deactivate then
                    local opened = live[message.from]
                    if opened ~= nil then
                        spans[#spans + 1] = { lane = opened.lane, top = opened.top, bottom = row }
                        live[message.from] = nil
                    end
                end
            end
        end
        return spans
    end

    -- Whether a lane draws a bar on this row.
    local function seq_lane_barred(spans, lane, row)
        for _, span in ipairs(spans) do
            if span.lane == lane and row >= span.top and row <= span.bottom then
                return true
            end
        end
        return false
    end

    -- The cells a lane's box claims: its label's padding either side of the lane
    -- centre.
    local function seq_box_extent(labels, centers, padding, lane)
        local reach = seq_reach(labels[lane + 1], padding)
        local center = centers[lane + 1]
        return { left = center - reach.left, right = center + reach.right }
    end

    -- Where each lane's lifeline runs: a created lane starts under the box that
    -- carries it, and a destroyed lane stops at the row that draws its `✕`.
    local function seq_lane_bounds(plans)
        local starts, stops = {}, {}
        for _, plan in ipairs(plans) do
            if plan.kind == "destroy" then
                stops[plan.lane] = plan.row
            else
                for _, box in ipairs(plan.boxes or {}) do
                    starts[box.lane] = plan.row + 1
                end
            end
        end
        return { starts = starts, stops = stops }
    end

    -- ─── frames ─────────────────────────────────────────────────────────────

    -- The cells a frame claims: the outer borders of the lanes its members use. A
    -- frame with no member spans every lane, so its wall still draws around the
    -- card.
    local function seq_frame_edges(lanes, lane_of, labels, centers, padding)
        local used = {}
        if #lanes == 0 then
            used = { 0, #labels - 1 }
        else
            for _, id in ipairs(lanes) do
                used[#used + 1] = lane_of[id] or 0
            end
        end
        local lo = used[1]
        local hi = used[1]
        for _, one in ipairs(used) do
            lo = math.min(lo, one)
            hi = math.max(hi, one)
        end
        return {
            left = centers[lo + 1] - seq_reach(labels[lo + 1], padding).left,
            right = centers[hi + 1] + seq_reach(labels[hi + 1], padding).right,
        }
    end

    -- The deepest frame a body opens: the columns a card reserves past its lanes.
    local function seq_frame_depth(body)
        local open = 0
        local deepest = 0
        for _, item in ipairs(body) do
            if item.kind == "frame_top" then
                open = open + 1
                deepest = math.max(deepest, open)
            elseif item.kind == "frame_bottom" then
                open = open - 1
            end
        end
        return deepest
    end

    -- A frame label cut to the cells its wall row has between the corner cells,
    -- keeping one blank cell either side of the text.
    local function seq_frame_text(label, left, right, width)
        local budget = math.min(right - left - 4, width - left - 4)
        if label == "" or budget < 2 then
            return ""
        end
        return label_cut(label, budget)
    end

    -- The cells a plan paints past the lanes it stands among: the note box, or the
    -- loop a message into its own lane hooks beside that lane.
    local function seq_plan_extent(plan)
        if plan.kind == "loop" then
            local hook = plan.hook
            local finish = plan.start + cell_length(plan.text)
            return { left = hook, right = math.max(hook + 2, finish - 1) }
        end
        if plan.kind ~= "note" then
            return nil
        end
        return { left = plan.left, right = plan.right }
    end

    -- The columns a frame must clear: every cell its members paint past the lane
    -- boxes widens the wall of each frame they stand inside.
    local function seq_frame_extents(plans)
        local need = {}
        for index = #plans, 1, -1 do
            local plan = plans[index]
            local extent = seq_plan_extent(plan)
            if extent ~= nil then
                for _, wall in ipairs(plan.walls or {}) do
                    local held = need[wall.frame]
                    if held == nil then
                        need[wall.frame] = { left = extent.left, right = extent.right }
                    else
                        held.left = math.min(held.left, extent.left)
                        held.right = math.max(held.right, extent.right)
                    end
                end
            end
        end
        return need
    end

    -- The cells a plan's row needs drawn.
    local function seq_plan_reach(plan)
        local need = 0
        for _, wall in ipairs(plan.walls or {}) do
            need = math.max(need, wall.right + 1)
        end
        local kind = plan.kind
        if kind == "frame_top" or kind == "frame_div" or kind == "frame_bottom" or kind == "note" then
            need = math.max(need, plan.right + 1)
        end
        if kind == "loop" then
            need = math.max(need, plan.start - 1)
        end
        local text = plan.text or ""
        if text ~= "" then
            need = math.max(need, plan.start + cell_length(text) + 1)
        end
        return need
    end

    -- One cell, written only when the card has that column.
    local function seq_put(grid, at, row, ch, full)
        if at >= full then
            return grid
        end
        return grid_put(grid, at, row, ch)
    end

    -- The side wall of every frame open at a plan's row, one `│` per frame either
    -- side.
    local function seq_walls_put(grid, plan, row, full)
        local out = grid
        for _, wall in ipairs(plan.walls or {}) do
            out = seq_put(out, wall.left, row, "│", full)
            out = seq_put(out, wall.right, row, "│", full)
        end
        return out
    end

    -- One frame wall row: the enclosing frames' side walls, this frame's corner
    -- cells, the run between them, and its label when it has one.
    local function seq_frame_row(grid, plan, row, open, close, full)
        local left = plan.left
        local right = plan.right
        local out = seq_walls_put(grid, plan, row, full)
        out = seq_put(out, left, row, open, full)
        out = seq_put(out, right, row, close, full)
        for _, at in ipairs(nu_range(left + 1, right)) do
            out = seq_put(out, at, row, "─", full)
        end
        local text = plan.text or ""
        if text ~= "" then
            local start = plan.start
            out = seq_put(out, start - 1, row, " ", full)
            out = flow_text(out, text, start, row, false, full)
            out = seq_put(out, start + cell_length(text), row, " ", full)
        end
        return out
    end

    -- ─── draw ───────────────────────────────────────────────────────────────

    -- One note prepared for drawing: the cells its box claims and the text it
    -- centres between its walls.
    local function seq_note_plan(note, lane_of, labels, centers, padding, width, reserve)
        local lanes = {}
        for index, id in ipairs(note.lanes) do
            lanes[index] = lane_of[id]
        end
        local kind = note.kind
        local extent
        if kind == "over" then
            local lo, hi = lanes[1], lanes[1]
            for _, one in ipairs(lanes) do
                lo = math.min(lo, one)
                hi = math.max(hi, one)
            end
            extent = {
                left = centers[lo + 1] - seq_reach(labels[lo + 1], padding).left,
                right = centers[hi + 1] + seq_reach(labels[hi + 1], padding).right,
            }
        else
            local lane = lanes[1]
            local center = centers[lane + 1]
            local reach = seq_reach(labels[lane + 1], padding)
            local box = math.min(
                cell_length(note.text) + 4,
                math.max(width - 2 * reserve, 1)
            )
            local left
            if kind == "left" then
                left = math.max(center - reach.left - box, reserve)
            else
                left = math.min(center + reach.right + 1, width - reserve - box)
            end
            extent = { left = left, right = left + box - 1 }
        end
        local left = math.max(extent.left, 0)
        local right = math.min(extent.right, width - 1)
        local interior = right - left - 1
        local written = note.text
        local room = interior - 2
        local text
        if written == "" or interior < 2 then
            text = ""
        elseif cell_length(written) + 2 <= interior then
            text = " " .. written .. " "
        elseif room >= 2 then
            text = " " .. label_cut(written, room) .. " "
        else
            text = label_cut(written, interior)
        end
        return {
            kind = "note",
            left = left,
            right = right,
            start = left + 1 + math.floor((interior - cell_length(text)) / 2),
            text = text,
        }
    end

    -- One message prepared for drawing: the arrow between two lanes with its text
    -- cut to the cells between them, or the loop a message into its own lane draws.
    local function seq_message_plan(message, lane_of, centers, width, edge, avoid)
        local from = lane_of[message.from]
        local to = lane_of[message.to]
        if from == to then
            local center = centers[from + 1]
            local hook = center + 1
            if avoid ~= nil then
                hook = avoid.right + 2
            end
            local start = hook + 4
            return {
                dashed = message.dashed,
                filled = message.filled,
                kind = "loop",
                lane = from,
                hook = hook,
                start = start,
                text = seq_text_cut(message.text, width - start),
            }
        end
        local lo = math.min(centers[from + 1], centers[to + 1])
        local hi = math.max(centers[from + 1], centers[to + 1])
        local left = lo + 1 + edge
        local right = hi - 1
        if avoid ~= nil then
            if avoid.left > lo then
                right = math.min(right, avoid.left - 2)
            end
            if avoid.right < hi then
                left = math.max(left, avoid.right + 2)
            end
        end
        local budget = math.max(right - left + 1, 0)
        local text = seq_text_cut(message.text, budget)
        return {
            dashed = message.dashed,
            filled = message.filled,
            kind = "arrow",
            from = from,
            to = to,
            edge = edge,
            start = left + math.floor((budget - cell_length(text)) / 2),
            text = text,
        }
    end

    -- The plans the card draws, in source order: one per message, one per note, one
    -- per `create` row, one per `destroy` row, and one per frame wall row.
    local function seq_plans(body, created, lane_of, lanes, centers, width, extents)
        local labels = lanes.labels
        local padding = lanes.padding
        local depth = seq_frame_depth(body)
        local rows = seq_body_rows(body)
        local spans = seq_activation_spans(body, lane_of)
        local plans, walls, boxed = {}, {}, {}
        for index, item in ipairs(body) do
            local at = index - 1
            local kind = item.kind
            local row = rows[index]
            if kind == "frame_top" then
                local edges = seq_frame_edges(item.lanes, lane_of, labels, centers, padding)
                local offset = depth - 1 - #walls
                local base_left = math.max(edges.left - 1 - offset, 0)
                local base_right = edges.right + 1 + offset
                local held = extents[at]
                local cleared_left = base_left
                local cleared_right = base_right
                if held ~= nil then
                    cleared_left = held.left - 1 - offset
                    cleared_right = held.right + 1 + offset
                end
                local left = math.max(math.min(base_left, cleared_left), 0)
                local right = math.max(base_right, cleared_right)
                plans[#plans + 1] = {
                    kind = "frame_top",
                    frame = at,
                    row = row,
                    boxes = {},
                    walls = seq_list_of(walls),
                    left = left,
                    right = right,
                    start = left + 3,
                    text = seq_frame_text(item.label, left, right, width),
                }
                walls[#walls + 1] = { frame = at, left = left, right = right }
            elseif kind == "frame_div" or kind == "frame_bottom" then
                local own = walls[#walls]
                local left = own.left
                local right = own.right
                local label = ""
                if kind == "frame_div" then
                    label = item.label
                end
                local open_walls = seq_list_of(walls)
                open_walls[#open_walls] = nil
                plans[#plans + 1] = {
                    kind = kind,
                    row = row,
                    boxes = {},
                    walls = open_walls,
                    left = left,
                    right = right,
                    start = left + 3,
                    text = seq_frame_text(label, left, right, width),
                }
                if kind == "frame_bottom" then
                    walls = open_walls
                end
            elseif kind == "destroy" then
                plans[#plans + 1] = {
                    kind = "destroy",
                    row = row,
                    boxes = {},
                    lane = lane_of[item.id],
                    walls = seq_list_of(walls),
                }
            elseif kind == "note" then
                local plan = seq_note_plan(item.note, lane_of, labels, centers, padding, width, depth)
                plan.row = row
                plan.boxes = {}
                plan.walls = seq_list_of(walls)
                plans[#plans + 1] = plan
            elseif kind == "activate" or kind == "deactivate" then
                plans[#plans + 1] = {
                    kind = kind,
                    row = row,
                    boxes = {},
                    walls = seq_list_of(walls),
                }
            elseif kind == "create" then
                local boxes = {}
                if not item.anchored then
                    local lane = lane_of[item.id]
                    local extent = seq_box_extent(labels, centers, padding, lane)
                    boxes[1] = { left = extent.left, right = extent.right, lane = lane }
                end
                plans[#plans + 1] = {
                    kind = "create",
                    row = row,
                    boxes = boxes,
                    walls = seq_list_of(walls),
                }
            else
                local message = item.message
                local from_lane = lane_of[message.from]
                local to_lane = lane_of[message.to]
                local low = math.min(from_lane, to_lane)
                local edge = 0
                if seq_lane_barred(spans, low, row) then
                    edge = 1
                end
                local boxes = {}
                for _, lane in ipairs(seq_uniq({ from_lane, to_lane })) do
                    if holds(created, lane) and not holds(boxed, lane) then
                        local extent = seq_box_extent(labels, centers, padding, lane)
                        boxes[#boxes + 1] = { left = extent.left, right = extent.right, lane = lane }
                    end
                end
                for _, box in ipairs(boxes) do
                    boxed[#boxed + 1] = box.lane
                end
                local avoid = nil
                if #boxes > 0 then
                    local left, right = boxes[1].left, boxes[1].right
                    for _, box in ipairs(boxes) do
                        left = math.min(left, box.left)
                        right = math.max(right, box.right)
                    end
                    avoid = { left = left, right = right }
                end
                local plan = seq_message_plan(message, lane_of, centers, width, edge, avoid)
                plan.row = row
                plan.boxes = boxes
                plan.walls = seq_list_of(walls)
                plans[#plans + 1] = plan
            end
        end
        return plans
    end

    -- One arrow between two lanes: a shaft of `─`, spaced when the block wrote the
    -- dashed form so the last cell before the head is always a dash, ending in the
    -- arrowhead beside the target's lifeline.
    local function seq_shaft(grid, plan, row, centers)
        local from = centers[plan.from + 1]
        local to = centers[plan.to + 1]
        local dashed = plan.dashed
        local filled = plan.filled
        local edge = plan.edge or 0
        local out = grid
        if to > from then
            local head = to - 1
            for _, at in ipairs(nu_range(from + 1 + edge, head)) do
                local ch = "─"
                if dashed and (head - 1 - at) % 2 == 1 then
                    ch = " "
                end
                out = grid_put(out, at, row, ch)
            end
            out = grid_put(out, head, row, filled and "▶" or ">")
        else
            local head = to + 1
            for _, at in ipairs(nu_range(head + 1, from)) do
                local ch = "─"
                if dashed and (at - head - 1) % 2 == 1 then
                    ch = " "
                end
                out = grid_put(out, at, row, ch)
            end
            out = grid_put(out, head, row, filled and "◀" or "<")
        end
        return out
    end

    -- One note row: the box's corners on the cells its plan claims, `─` between
    -- them, and the text centred over the dashes.
    local function seq_note_row(grid, plan, row, full)
        local left = plan.left
        local right = plan.right
        local out = seq_put(grid, left, row, "┌", full)
        out = seq_put(out, right, row, "┐", full)
        for _, at in ipairs(nu_range(left + 1, right)) do
            out = seq_put(out, at, row, "─", full)
        end
        if plan.text ~= "" then
            out = flow_text(out, plan.text, plan.start, row, false, full)
        end
        return out
    end

    -- One card line as it prints: the blanks after the last drawn cell dropped, and
    -- the line cut to the card's width when even the tight rung's lane set stands
    -- wider than the card.
    local function seq_line_fit(line, width)
        if width < 1 then
            return ""
        end
        local drawn = trim_right(line)
        if cell_length(drawn) <= width then
            return drawn
        end
        return trim_right(cell_slice(drawn, 1, width))
    end

    -- One participant box on one row: its corners, the dashes either side of the
    -- label, and the label itself.
    local function seq_box_row(grid, label, center, padding, row, full)
        local span = cell_length(label)
        local reach = seq_reach(label, padding)
        local left = center - reach.left
        local right = center + reach.right
        local label_at = left + padding
        local out = seq_put(grid, left, row, "┌", full)
        for _, at in ipairs(nu_range(left + 1, label_at)) do
            out = seq_put(out, at, row, "─", full)
        end
        for _, at in ipairs(nu_range(label_at + span, right)) do
            out = seq_put(out, at, row, "─", full)
        end
        out = seq_put(out, right, row, "┐", full)
        return flow_text(out, label, label_at, row, false, full)
    end

    -- The activation bars: `┐` where a span opens, `│` across it, `┘` where it
    -- closes, in the column one cell right of the lane's lifeline.
    local function seq_bars(grid, spans, centers, full)
        local out = grid
        for _, span in ipairs(spans) do
            local at = centers[span.lane + 1] + 1
            local top = span.top
            local bottom = span.bottom
            out = seq_put(out, at, top, "┐", full)
            if bottom > top + 1 then
                for _, row in ipairs(nu_range(top + 1, bottom)) do
                    out = seq_put(out, at, row, "│", full)
                end
            end
            out = seq_put(out, at, bottom, "┘", full)
        end
        return out
    end

    -- The card for a sequence block: the participant boxes over their lifelines,
    -- one row per message in source order, each note on its own row above the
    -- message it precedes, the walls of every frame around the rows its members
    -- claim, and the bar an activation opens beside a lifeline until the message
    -- that closes it.
    local function render_sequence(content, width)
        local ok, parsed = pcall(parse_sequence, content)
        if not ok then
            return fallback_card(content, width)
        end
        local participants = seq_ordered(parsed.participants, parsed.messages)
        local lane_of = seq_lane_of(participants)
        local body = parsed.body
        -- A frame's walls are their own cells, so the lane ladder pays for one
        -- column either side per level of nesting before it sizes the boxes.
        local depth = seq_frame_depth(body)
        local lanes = seq_lanes(seq_labels(participants), math.max(width - 2 * depth, 1))
        local padding = lanes.padding
        local centers = {}
        for index, center in ipairs(lanes.centers) do
            centers[index] = center + depth
        end
        local created = {}
        for index, one in ipairs(participants) do
            if one.created then
                created[#created + 1] = index - 1
            end
        end
        local spans = seq_activation_spans(body, lane_of)
        local rough = seq_plans(body, created, lane_of, lanes, centers, width, {})
        local plans = seq_plans(
            body, created, lane_of, lanes, centers, width, seq_frame_extents(rough)
        )
        local drawn = 1
        for _, item in ipairs(body) do
            drawn = drawn + seq_entry_height(item)
        end
        local height = math.max(drawn, 2)
        local natural = lanes.span + 2 * depth
        for _, plan in ipairs(plans) do
            local reach = math.min(seq_plan_reach(plan), width)
            if reach > natural then
                natural = reach
            end
        end
        local bounds = seq_lane_bounds(plans)
        local grid = grid_new(height, natural)
        for index = 0, #centers - 1 do
            if not holds(created, index) then
                grid = seq_box_row(grid, lanes.labels[index + 1], centers[index + 1], padding, 0, natural)
            end
        end
        for index = 0, #centers - 1 do
            local start = bounds.starts[index] or 1
            local stop = bounds.stops[index] or (height - 1)
            if start <= stop then
                for row = start, stop do
                    grid = grid_put(grid, centers[index + 1], row, "│")
                end
            end
        end
        grid = seq_bars(grid, spans, centers, natural)
        for _, plan in ipairs(plans) do
            local row = plan.row
            local text = plan.text or ""
            local kind = plan.kind
            for _, box in ipairs(plan.boxes or {}) do
                local lane = box.lane
                grid = seq_box_row(
                    grid, lanes.labels[lane + 1], centers[lane + 1], padding, row, natural
                )
            end
            if kind == "frame_top" then
                grid = seq_frame_row(grid, plan, row, "┌", "┐", natural)
            elseif kind == "frame_div" then
                grid = seq_frame_row(grid, plan, row, "├", "┤", natural)
            elseif kind == "frame_bottom" then
                grid = seq_frame_row(grid, plan, row, "└", "┘", natural)
            elseif kind == "destroy" then
                grid = seq_walls_put(grid, plan, row, natural)
                grid = seq_put(grid, centers[plan.lane + 1], row, "✕", natural)
            elseif kind == "note" then
                grid = seq_walls_put(grid, plan, row, natural)
                grid = seq_note_row(grid, plan, row, natural)
            elseif kind == "activate" or kind == "deactivate" then
                grid = seq_walls_put(grid, plan, row, natural)
            elseif kind == "create" then
                grid = seq_walls_put(grid, plan, row, natural)
            elseif kind == "loop" then
                grid = seq_walls_put(grid, plan, row, natural)
                local hook = plan.hook
                grid = seq_put(grid, hook, row, "└", natural)
                grid = seq_put(grid, hook + 1, row, "─", natural)
                grid = seq_put(grid, hook + 2, row, plan.filled and "▶" or ">", natural)
                if text ~= "" then
                    grid = flow_text(grid, text, plan.start, row, false, natural)
                end
            else
                grid = seq_walls_put(grid, plan, row, natural)
                if text ~= "" then
                    grid = flow_text(grid, text, plan.start, row, false, natural)
                end
                grid = seq_walls_put(grid, plan, row + 1, natural)
                grid = seq_shaft(grid, plan, row + 1, centers)
            end
        end
        local out = {}
        for index, row in ipairs(grid) do
            out[index] = seq_line_fit(table.concat(row), width)
        end
        return table.concat(out, "\n")
    end

    return parse_sequence, render_sequence
end)()

-- ─── mindmap ────────────────────────────────────────────────────────────────

LATE.parse_mindmap, LATE.render_mindmap = (function()
    -- The text a node's trailing `::icon(...)` suffix leaves: the suffix dropped
    -- where the line writes it at its end, the text unchanged where it does not.
    local function mindmap_drop_icon(text)
        local start = 1
        while true do
            local at = text:find("::icon(", start, true)
            if at == nil then
                return text
            end
            local close = text:find(")", at + 7, true)
            if close ~= nil and trim(text:sub(close + 1)) == "" then
                return text:sub(1, at - 1)
            end
            start = at + 1
        end
    end

    -- The node one line names: its id, the label the card shows and the shape the
    -- box draws. A line that names no node this renderer draws — an empty text, or
    -- a shape outside the accepted forms — answers a record carrying `bad`.
    local function mindmap_node_of(text)
        local written = trim(mindmap_drop_icon(trim(text)))
        if written == "" then
            return { bad = true }
        end
        local lead = written:sub(1, 2)
        if lead == "((" or lead == "{{" or lead == ")(" or lead == "))" then
            return { bad = true }
        end
        local bare = ""
        if written:sub(1, 1) == "(" and written:sub(-1) == ")" then
            bare = trim(cell_slice(written, 2, cell_length(written) - 1))
        end
        local shape = ""
        local inner = written
        if bare ~= "" then
            shape = "round"
            inner = bare
        end
        local id, label = inner:match('^([A-Za-z0-9_.%-]+)%["([^"]*)"%]$')
        if id ~= nil then
            return { id = id, label = label, shape = shape }
        end
        local quoted = inner:match('^"([^"]*)"$')
        if quoted ~= nil then
            return { id = quoted, label = quoted, shape = shape }
        end
        return { id = inner, label = inner, shape = shape }
    end

    -- The tree record of one node and the entries that name it as their parent, in
    -- authored order.
    local function mindmap_tree(node, entries)
        local kids = {}
        for _, one in ipairs(entries) do
            if one.parent == node.id then
                kids[#kids + 1] = one
            end
        end
        table.sort(kids, function(left, right) return left.order < right.order end)
        local children = {}
        for _, one in ipairs(kids) do
            local below = {}
            for _, held in ipairs(entries) do
                if held.id ~= one.id then
                    below[#below + 1] = held
                end
            end
            children[#children + 1] = mindmap_tree(one, below)
        end
        return {
            id = node.id,
            label = node.label,
            shape = node.shape,
            children = children,
        }
    end

    -- The tree a mindmap block declares: the first body line is the root, and each
    -- later line nests one level deeper where it is indented deeper than the line
    -- before it, stays a sibling where it is indented the same, and closes nesting
    -- where it is indented less. The step between two levels is the first nesting's
    -- indent, so a line that jumps more than that rejects, as does a line that
    -- lands between two levels.
    local function parse_mindmap(content)
        local stripped = strip_frontmatter(content)
        local dropped = #lines_of(content) - #lines_of(stripped)
        local body = {}
        for index, raw in ipairs(lines_of(stripped)) do
            local text = trim(raw)
            if text ~= "" and text:sub(1, 2) ~= "%%" then
                body[#body + 1] = {
                    line = index + dropped,
                    indent = #raw - #text,
                    text = text,
                }
            end
        end
        if #body == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local head = body[1]
        local family = first_word(head.text)
        if family ~= "mindmap" then
            error(string.format("  line %d: %s\n  why: unknown family", head.line, family), 0)
        end
        if #body == 1 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared", head.line, head.text
            ), 0)
        end
        local entries = {}
        local chain = {}
        local indents = {}
        local step = 0
        local prev_indent = 0
        local prev_depth = 0
        local order = 0
        for index = 2, #body do
            local row = body[index]
            local line = row.line
            local indent = row.indent
            local text = row.text
            local parsed = mindmap_node_of(text)
            if parsed.bad then
                error(string.format(
                    "  line %d: %s\n  why: not a recognizable mindmap statement", line, text
                ), 0)
            end
            if #entries == 0 then
                entries[1] = {
                    id = parsed.id,
                    label = parsed.label,
                    shape = parsed.shape,
                    parent = "",
                    order = 0,
                }
                chain = { parsed.id }
                indents = { indent }
                prev_indent = indent
                prev_depth = 0
                order = 1
            else
                local depth = 0
                local jumped = false
                if indent > prev_indent then
                    if step == 0 then
                        step = indent - prev_indent
                    end
                    jumped = (indent - prev_indent) ~= step
                    depth = prev_depth + 1
                elseif indent == prev_indent then
                    depth = prev_depth
                else
                    local held = nil
                    for at, one in ipairs(indents) do
                        if one > indent then
                            held = at - 1
                            break
                        end
                    end
                    if held == nil then
                        jumped = true
                    else
                        depth = held
                    end
                end
                if not jumped and depth == 0 then
                    jumped = true
                end
                if jumped then
                    error(string.format(
                        "  line %d: %s\n  why: the node %s jumps more than one level",
                        line, text, parsed.label
                    ), 0)
                end
                local parent = chain[depth]
                local known = false
                for _, one in ipairs(entries) do
                    if one.id == parsed.id then
                        known = true
                        break
                    end
                end
                if not known then
                    entries[#entries + 1] = {
                        id = parsed.id,
                        label = parsed.label,
                        shape = parsed.shape,
                        parent = parent,
                        order = order,
                    }
                    order = order + 1
                end
                local kept = {}
                for at = 1, depth do
                    kept[at] = chain[at]
                end
                kept[#kept + 1] = parsed.id
                chain = kept
                local kept_indents = {}
                for at = 1, depth do
                    kept_indents[at] = indents[at]
                end
                kept_indents[#kept_indents + 1] = indent
                indents = kept_indents
                prev_indent = indent
                prev_depth = depth
            end
        end
        local rest = {}
        for index = 2, #entries do
            rest[#rest + 1] = entries[index]
        end
        return mindmap_tree(entries[1], rest)
    end

    -- The longest label the tree carries.
    local function mindmap_longest(node)
        local longest = cell_length(node.label)
        for _, child in ipairs(node.children) do
            local below = mindmap_longest(child)
            if below > longest then
                longest = below
            end
        end
        return longest
    end

    -- One node followed by its subtree, first-seen order.
    local function mindmap_preorder(node)
        local out = { node }
        for _, child in ipairs(node.children) do
            for _, held in ipairs(mindmap_preorder(child)) do
                out[#out + 1] = held
            end
        end
        return out
    end

    -- The nodes of one side: the root's children of that parity in authored order,
    -- each with its own subtree in first-seen order.
    local function mindmap_side_of(kids, parity)
        local out = {}
        for index, one in ipairs(kids) do
            if (index - 1) % 2 == parity then
                for _, held in ipairs(mindmap_preorder(one)) do
                    out[#out + 1] = held
                end
            end
        end
        return out
    end

    -- The width one box takes: its label between the two walls, never narrower
    -- than five.
    local function mindmap_box_width(shape, label)
        local span = cell_length(label) + 4 + flow_shape_extra(shape)
        if span < 5 then
            return 5
        end
        return span
    end

    -- One side's boxes, stacked from `start` down at three rows each.
    local function mindmap_stack(nodes, cut, start)
        local out = {}
        local at = start
        for _, node in ipairs(nodes) do
            local label = label_cut(node.label, cut)
            out[#out + 1] = {
                top = at,
                wide = mindmap_box_width(node.shape, label),
                label = label,
                shape = node.shape,
            }
            at = at + 3
        end
        return out
    end

    -- One side's rail: a turn off the root's wall at the root's middle row, a
    -- vertical run down the side, and a joint on each stacked box's middle row
    -- reached by a run from that box's wall.
    local function mindmap_rail(grid, boxes, rail, wall, edge_of, leftward)
        local out = grid
        local last = ((#boxes - 1) * 3) + 5
        for row = 1, last do
            out = grid_put(out, rail, row, "│")
        end
        for at = math.min(rail, wall) + 1, math.max(rail, wall) - 1 do
            out = grid_put(out, at, 1, "─")
        end
        local turn = "┐"
        if leftward then
            turn = "┌"
        end
        out = grid_put(out, rail, 1, turn)
        for index = 1, #boxes do
            local box = boxes[index]
            local mid = box.top + 1
            local last_one = index == #boxes
            local joint
            if leftward then
                joint = "┤"
                if last_one then
                    joint = "┘"
                end
            else
                joint = "├"
                if last_one then
                    joint = "└"
                end
            end
            out = grid_put(out, rail, mid, joint)
            local from = rail + 1
            local to = edge_of - 1
            if leftward then
                from = box.wide
                to = rail - 1
            end
            for at = from, to do
                out = grid_put(out, at, mid, "─")
            end
        end
        return out
    end

    -- One card's lines at the label budget `cut`: the root box on its top-centre
    -- band, the left column and its rail, the right column and its rail.
    local function mindmap_lines(root, cut)
        local kids = root.children
        local left_boxes = mindmap_stack(mindmap_side_of(kids, 0), cut, 4)
        local right_boxes = mindmap_stack(mindmap_side_of(kids, 1), cut, 4)
        local root_label = label_cut(root.label, cut)
        local root_w = mindmap_box_width(root.shape, root_label)
        local lw = 0
        for _, box in ipairs(left_boxes) do
            if box.wide > lw then
                lw = box.wide
            end
        end
        local rw = 0
        for _, box in ipairs(right_boxes) do
            if box.wide > rw then
                rw = box.wide
            end
        end
        local rail_l = -1
        local root_x = 0
        if #left_boxes > 0 then
            rail_l = lw + 1
            root_x = lw + 3
        end
        local rail_r = -1
        local right_x = 0
        if #right_boxes > 0 then
            rail_r = root_x + root_w + 1
            right_x = rail_r + 2
        end
        local total = root_w
        if #right_boxes > 0 then
            total = right_x + rw
        elseif #left_boxes > 0 then
            total = root_x + root_w
        end
        local tall = math.max(#left_boxes, #right_boxes)
        local height = 3
        if tall > 0 then
            height = 4 + (3 * tall)
        end
        local grid = grid_new(height, total)
        grid = flow_box(grid, root_x, 0, root_w, root_label, root.shape, false, total)
        for _, box in ipairs(left_boxes) do
            grid = flow_box(grid, 0, box.top, box.wide, box.label, box.shape, false, total)
        end
        for _, box in ipairs(right_boxes) do
            grid = flow_box(grid, right_x, box.top, box.wide, box.label, box.shape, false, total)
        end
        if #left_boxes > 0 then
            grid = mindmap_rail(grid, left_boxes, rail_l, root_x, 0, true)
        end
        if #right_boxes > 0 then
            grid = mindmap_rail(grid, right_boxes, rail_r, root_x + root_w - 1, right_x, false)
        end
        local out = {}
        for index, row in ipairs(grid) do
            out[index] = trim_right(table.concat(row))
        end
        return out
    end

    -- Whether every line of a drawing fits the card after its trailing blanks drop.
    local function mindmap_lines_fit(lines, width)
        for _, row in ipairs(lines) do
            if cell_length(trim_right(row)) > width then
                return false
            end
        end
        return true
    end

    -- The card for a mindmap block: the label budget shrunk until the drawing fits
    -- the card, every line then held to the width, and the verbatim source for a
    -- block this renderer does not accept — the parse throws at the line it rejects.
    local function render_mindmap(content, width)
        local ok, parsed = pcall(parse_mindmap, content)
        if not ok then
            return fallback_card(content, width)
        end
        local cut = mindmap_longest(parsed)
        local lines = mindmap_lines(parsed, cut)
        while not mindmap_lines_fit(lines, width) and cut > 1 do
            cut = cut - 1
            lines = mindmap_lines(parsed, cut)
        end
        local out = {}
        for index, row in ipairs(lines) do
            out[index] = flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end

    return parse_mindmap, render_mindmap
end)()

-- ─── gitgraph ───────────────────────────────────────────────────────────────

LATE.parse_gitgraph, LATE.render_gitgraph = (function()
    -- The `id: "…"` an attribute list names, or `""` where it names none.
    local function gitgraph_attr(attrs, name)
        local search = name .. ":"
        local at = 1
        while true do
            local found = attrs:find(search, at, true)
            if found == nil then
                return ""
            end
            local p = found + #search
            while attrs:sub(p, p):match("%s") do
                p = p + 1
            end
            if attrs:sub(p, p) == '"' then
                local close = attrs:find('"', p + 1, true)
                if close ~= nil then
                    return attrs:sub(p + 1, close - 1)
                end
            end
            at = found + 1
        end
    end

    -- The attribute list without every `key: value` pair the key names: a text key
    -- takes a quoted text and a word key takes the non-blank run after its colon.
    local function gitgraph_attr_strip(text, key, quoted)
        local out = text
        local search = key .. ":"
        local at = 1
        while true do
            local found = out:find(search, at, true)
            if found == nil then
                return out
            end
            local p = found + #search
            while out:sub(p, p):match("%s") do
                p = p + 1
            end
            local stop = nil
            if quoted then
                if out:sub(p, p) == '"' then
                    local close = out:find('"', p + 1, true)
                    if close ~= nil then
                        stop = close
                    end
                end
            else
                local q = p
                while q <= #out and not out:sub(q, q):match("%s") do
                    q = q + 1
                end
                if q > p then
                    stop = q - 1
                end
            end
            if stop == nil then
                at = found + 1
            else
                out = out:sub(1, found - 1) .. out:sub(stop + 1)
                at = found
            end
        end
    end

    -- Whether every attribute of one statement is a `key: value` pair of the keys
    -- the statement kind accepts: `id` and `tag` carry text, `type` and `order`
    -- take a word or a number. `false` answers any other text on the line, and any
    -- key outside the kind's own list.
    local function gitgraph_attrs_ok(attrs, keys)
        local rest = trim(attrs)
        for _, key in ipairs(keys) do
            local quoted = key == "id" or key == "tag"
            rest = trim(gitgraph_attr_strip(rest, key, quoted))
        end
        return rest == ""
    end

    -- The name a `keyword <name>` statement carries, or `nil` where the statement
    -- is that keyword with no bare name after it.
    local function gitgraph_name_after(statement, keyword)
        local rest = statement:match("^" .. keyword .. "%s+(.+)$")
        if rest == nil or rest:match("^[A-Za-z0-9_.%-]+$") == nil then
            return nil
        end
        return rest
    end

    -- The branch a `merge <name> [<attrs>]` statement names and the attribute text
    -- after it, or `nil` for a statement that merges nothing.
    local function gitgraph_merge_of(statement)
        local after = statement:match("^merge%s+(.+)$")
        if after == nil then
            return nil
        end
        local name, tail = after:match("^([A-Za-z0-9_.%-]+)(.*)$")
        if name == nil then
            return nil
        end
        if tail == "" then
            return { name = name, attrs = "" }
        end
        local attrs = tail:match("^%s+(.+)$")
        if attrs == nil then
            return nil
        end
        return { name = name, attrs = trim(attrs) }
    end

    -- The record a gitgraph block declares: its branches in first-seen order —
    -- `main` first, each with the column its rail starts at and the last column it
    -- reaches — and its commit and merge events in declaration order, one per
    -- column. Every reject names the statement as written, its physical line, and
    -- the family the header declared.
    local function parse_gitgraph(content)
        local statements = statements_of(content)
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local header = statements[1].statement
        local header_line = statements[1].line
        local family = first_word(header)
        if family ~= "gitGraph" and family ~= "gitgraph" then
            error(string.format("  line %d: %s\n  why: unknown family", header_line, family), 0)
        end
        local names = { "main" }
        local starts = { main = 0 }
        local ends = { main = 0 }
        local current = "main"
        local events = {}
        for index = 2, #statements do
            local statement = statements[index].statement
            local line = statements[index].line
            local col = #events
            local opened = gitgraph_name_after(statement, "branch")
            local switched = gitgraph_name_after(statement, "checkout")
            local merged = gitgraph_merge_of(statement)
            if statement == "commit" or statement:sub(1, 7) == "commit " then
                local attrs = ""
                if #statement > 6 then
                    attrs = trim(statement:sub(7))
                end
                if not gitgraph_attrs_ok(attrs, { "id", "tag", "type", "order" }) then
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable %s statement",
                        line, statement, family
                    ), 0)
                end
                ends[current] = math.max(ends[current], col)
                events[#events + 1] = {
                    col = col,
                    branch = current,
                    kind = "commit",
                    from = "",
                    id = gitgraph_attr(attrs, "id"),
                    tag = gitgraph_attr(attrs, "tag"),
                }
            elseif opened ~= nil then
                if holds(names, opened) then
                    error(string.format(
                        "  line %d: %s\n  why: the branch %s is declared twice",
                        line, statement, opened
                    ), 0)
                end
                names[#names + 1] = opened
                starts[opened] = col
                ends[opened] = col
                ends[current] = math.max(ends[current], col)
                current = opened
            elseif switched ~= nil then
                if not holds(names, switched) then
                    error(string.format(
                        "  line %d: %s\n  why: the branch %s is not declared",
                        line, statement, switched
                    ), 0)
                end
                current = switched
            elseif merged ~= nil then
                if not gitgraph_attrs_ok(merged.attrs, { "id" }) then
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable %s statement",
                        line, statement, family
                    ), 0)
                end
                if not holds(names, merged.name) then
                    error(string.format(
                        "  line %d: %s\n  why: the branch %s is not declared",
                        line, statement, merged.name
                    ), 0)
                end
                ends[current] = math.max(ends[current], col)
                ends[merged.name] = math.max(ends[merged.name], col)
                events[#events + 1] = {
                    col = col,
                    branch = current,
                    kind = "merge",
                    from = merged.name,
                    id = gitgraph_attr(merged.attrs, "id"),
                    tag = "",
                }
            else
                error(string.format(
                    "  line %d: %s\n  why: not a recognizable %s statement",
                    line, statement, family
                ), 0)
            end
        end
        if #events == 0 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared", header_line, header
            ), 0)
        end
        local branches = {}
        for index, name in ipairs(names) do
            branches[index] = {
                name = name,
                row = index - 1,
                start = starts[name],
                last = ends[name],
            }
        end
        return { branches = branches, events = events }
    end

    -- The longest id or tag an event carries.
    local function gitgraph_longest(plan)
        local longest = 1
        for _, event in ipairs(plan.events) do
            for _, text in ipairs({ event.id, event.tag }) do
                local span = cell_length(text)
                if span > longest then
                    longest = span
                end
            end
        end
        return longest
    end

    -- The column pitch the labels need at the budget `cut`: a dot's column, a
    -- blank, then the label the column carries.
    local function gitgraph_pitch(plan, cut)
        local pitch = 4
        for _, event in ipairs(plan.events) do
            for _, text in ipairs({ event.id, event.tag }) do
                local span = cell_length(label_cut(text, cut))
                if span + 3 > pitch then
                    pitch = span + 3
                end
            end
        end
        return pitch
    end

    -- The rail row of the branch named `name`: the middle row of its row block.
    local function gitgraph_rail_row(plan, name)
        for _, branch in ipairs(plan.branches) do
            if branch.name == name then
                return (branch.row * 4) + 1
            end
        end
        return -1
    end

    -- The branch a branch was opened from: the branch whose rail spans its start
    -- column one row above it, and `main` where none does.
    local function gitgraph_parent_of(plan, name)
        local held = nil
        for _, branch in ipairs(plan.branches) do
            if branch.name == name then
                held = branch
                break
            end
        end
        if held == nil then
            return "main"
        end
        local parent = "main"
        for _, branch in ipairs(plan.branches) do
            if branch.row < held.row
                and branch.start <= held.start
                and branch.last >= held.start
            then
                parent = branch.name
            end
        end
        return parent
    end

    -- The elbow one rail joins another by at column `x`: the joint on the row the
    -- run leaves, the vertical cells between, and the corner on the row it reaches
    -- (a dot the rail carries at that column stands in its place).
    local function gitgraph_elbow(grid, x, from_y, to_y, through)
        if from_y == to_y then
            return grid
        end
        local out = grid
        local down = to_y > from_y
        local joint
        if down then
            joint = "┐"
            if through then
                joint = "┬"
            end
        else
            joint = "┘"
            if through then
                joint = "┴"
            end
        end
        out = grid_put(out, x, from_y, joint)
        for row = math.min(from_y, to_y) + 1, math.max(from_y, to_y) - 1 do
            out = grid_put(out, x, row, "│")
        end
        if grid_at(out, x, to_y, "") == "─" then
            local corner = "┌"
            if down then
                corner = "└"
            end
            out = grid_put(out, x, to_y, corner)
        end
        return out
    end

    -- One card's lines at the label budget `cut`: a row block per branch (the label
    -- row, the rail row, the tag row, a blank), a column per event, the rail runs,
    -- the dots and the elbows a branch and a merge join their rails by.
    local function gitgraph_lines(plan, cut)
        local branches = plan.branches
        local events = plan.events
        local pitch = gitgraph_pitch(plan, cut)
        local total = math.max((#events - 1) * pitch + pitch, 1)
        local height = math.max((#branches - 1) * 4 + 3, 1)
        local grid = grid_new(height, total)
        for _, branch in ipairs(branches) do
            local y = (branch.row * 4) + 1
            for x = branch.start * pitch, branch.last * pitch do
                if x < total then
                    grid = grid_put(grid, x, y, "─")
                end
            end
        end
        for _, event in ipairs(events) do
            local x = event.col * pitch
            local y = gitgraph_rail_row(plan, event.branch)
            local room = pitch - 3
            local id = label_cut(event.id, room)
            local tag = label_cut(event.tag, room)
            if id ~= "" then
                grid = flow_text(grid, id, x + 2, y - 1, false, total)
            end
            if tag ~= "" then
                grid = flow_text(grid, tag, x + 2, y + 1, false, total)
            end
            grid = grid_put(grid, x, y, "●")
        end
        for index = 2, #branches do
            local branch = branches[index]
            local x = branch.start * pitch
            local y = (branch.row * 4) + 1
            local parent = gitgraph_parent_of(plan, branch.name)
            local through = false
            for _, one in ipairs(branches) do
                if one.name == parent and one.last > branch.start then
                    through = true
                end
            end
            grid = gitgraph_elbow(grid, x, gitgraph_rail_row(plan, parent), y, through)
        end
        for _, event in ipairs(events) do
            if event.kind == "merge" then
                local x = event.col * pitch
                local y = gitgraph_rail_row(plan, event.branch)
                local fy = gitgraph_rail_row(plan, event.from)
                grid = gitgraph_elbow(grid, x, fy, y, false)
            end
        end
        local out = {}
        for _, row in ipairs(grid) do
            out[#out + 1] = trim_right(table.concat(row))
        end
        while #out > 0 and out[#out] == "" do
            table.remove(out)
        end
        return out
    end

    -- Whether every line of a drawing fits the card after its trailing blanks drop.
    local function gitgraph_lines_fit(lines, width)
        for _, row in ipairs(lines) do
            if cell_length(trim_right(row)) > width then
                return false
            end
        end
        return true
    end

    -- The card for a gitgraph block: the label budget shrunk until the drawing fits
    -- the card, every line held to the width, and the verbatim source for a block
    -- this renderer does not accept — the parse throws at the line it rejects.
    local function render_gitgraph(content, width)
        local ok, plan = pcall(parse_gitgraph, content)
        if not ok then
            return fallback_card(content, width)
        end
        local cut = gitgraph_longest(plan)
        local lines = gitgraph_lines(plan, cut)
        while not gitgraph_lines_fit(lines, width) and cut > 1 do
            cut = cut - 1
            lines = gitgraph_lines(plan, cut)
        end
        local out = {}
        for index, row in ipairs(lines) do
            out[index] = flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end

    return parse_gitgraph, render_gitgraph
end)()

-- ─── timeline ───────────────────────────────────────────────────────────────

LATE.parse_timeline, LATE.render_timeline = (function()
    -- The statement keywords outside this round's timeline body: a line that opens
    -- with one rejects under the family rather than reading as a period.
    local TIMELINE_FOREIGN = { "classDef", "class", "style", "linkStyle" }

    -- The record a timeline block declares: its periods in declaration order, each
    -- with the event rows written on its line, split on `:` and trimmed. Every
    -- reject names the statement as written, its physical line, and the family the
    -- header declared.
    local function parse_timeline(content)
        local statements = statements_of(content)
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local header = statements[1].statement
        local header_line = statements[1].line
        if header ~= "timeline" then
            error(string.format(
                "  line %d: %s\n  why: unknown family", header_line, first_word(header)
            ), 0)
        end
        local periods = {}
        for index = 2, #statements do
            local statement = statements[index].statement
            local line = statements[index].line
            local skip = statement == "title" or statement:sub(1, 6) == "title "
                or statement == "section" or statement:sub(1, 8) == "section "
            if not skip then
                if statement:sub(1, 1) == ":" then
                    error(string.format(
                        "  line %d: %s\n  why: the period is missing before the :",
                        line, statement
                    ), 0)
                end
                if holds(TIMELINE_FOREIGN, first_word(statement)) then
                    error(string.format(
                        "  line %d: %s\n  why: not a recognizable timeline statement",
                        line, statement
                    ), 0)
                end
                local parts = {}
                for _, one in ipairs(split_row(statement, ":")) do
                    parts[#parts + 1] = trim(one)
                end
                local events = {}
                for at = 2, #parts do
                    if parts[at] ~= "" then
                        events[#events + 1] = parts[at]
                    end
                end
                periods[#periods + 1] = { period = parts[1], events = events }
            end
        end
        if #periods == 0 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared", header_line, header
            ), 0)
        end
        return { periods = periods }
    end

    -- Every line one period's column carries: its period text and its events.
    local function timeline_texts_of(column)
        local texts = { column.period }
        for _, event in ipairs(column.events) do
            texts[#texts + 1] = event
        end
        return texts
    end

    -- The longest line one period's column carries, its period text or any of its
    -- events.
    local function timeline_longest(plan)
        local longest = 1
        for _, column in ipairs(plan.periods) do
            for _, text in ipairs(timeline_texts_of(column)) do
                local span = cell_length(text)
                if span > longest then
                    longest = span
                end
            end
        end
        return longest
    end

    -- The span one period's column band draws at the label budget `cut`: its
    -- longest line and a blank either side, never narrower than the narrowest box
    -- body.
    local function timeline_span(column, cut)
        local longest = 1
        for _, text in ipairs(timeline_texts_of(column)) do
            local span = cell_length(label_cut(text, cut))
            if span > longest then
                longest = span
            end
        end
        local body = math.max(longest + 2, FLOW_BODY_MIN)
        return body + 2
    end

    -- One card's lines at the label budget `cut`: the period columns left to right,
    -- one blank between bands, each band as wide as the longest line its own column
    -- carries, the period in a header box over plain text rows of the events the
    -- column declares, the walls closed past its last event row.
    local function timeline_lines(plan, cut)
        local total = #plan.periods - 1
        for _, column in ipairs(plan.periods) do
            total = total + timeline_span(column, cut)
        end
        local height = 1
        for _, column in ipairs(plan.periods) do
            local tall = 3
            if #column.events > 0 then
                tall = 4 + #column.events
            end
            if tall > height then
                height = tall
            end
        end
        local grid = grid_new(height, total)
        local left = 0
        for _, column in ipairs(plan.periods) do
            local span = timeline_span(column, cut)
            local last = left + span - 1
            local events = column.events
            grid = flow_box(
                grid, left, 0, span, label_cut(column.period, span - 4), "square", false, total
            )
            if #events > 0 then
                for index, event in ipairs(events) do
                    local y = 3 + index - 1
                    grid = grid_put(grid, left, y, "│")
                    grid = grid_put(grid, last, y, "│")
                    grid = flow_text(
                        grid, label_cut(event, span - 4), left + 2, y, false, total
                    )
                end
                local bottom = 3 + #events
                for at = 1, span - 2 do
                    grid = grid_put(grid, left + at, bottom, "─")
                end
                grid = grid_put(grid, left, bottom, "└")
                grid = grid_put(grid, last, bottom, "┘")
            end
            left = left + span + 1
        end
        local out = {}
        for _, row in ipairs(grid) do
            out[#out + 1] = trim_right(table.concat(row))
        end
        while #out > 0 and out[#out] == "" do
            table.remove(out)
        end
        return out
    end

    -- Whether every line of a drawing fits the card after its trailing blanks drop.
    local function timeline_lines_fit(lines, width)
        for _, row in ipairs(lines) do
            if cell_length(trim_right(row)) > width then
                return false
            end
        end
        return true
    end

    -- The card for a timeline block: the label budget shrunk until the drawing fits
    -- the card, every line held to the width, and the verbatim source for a block
    -- this renderer does not accept — the parse throws at the line it rejects.
    local function render_timeline(content, width)
        local ok, plan = pcall(parse_timeline, content)
        if not ok then
            return fallback_card(content, width)
        end
        local cut = timeline_longest(plan)
        local lines = timeline_lines(plan, cut)
        while not timeline_lines_fit(lines, width) and cut > 1 do
            cut = cut - 1
            lines = timeline_lines(plan, cut)
        end
        local out = {}
        for index, row in ipairs(lines) do
            out[index] = flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end

    return parse_timeline, render_timeline
end)()

-- ─── treeview ───────────────────────────────────────────────────────────────

LATE.parse_treeview, LATE.render_treeview = (function()
    -- The text a node's trailing `icon(name)` suffix leaves: the suffix dropped
    -- where the line writes it at its end, the text unchanged where it does not.
    local function treeview_drop_icon(text)
        local start = 1
        while true do
            local at = text:find("icon(", start, true)
            if at == nil then
                return text
            end
            local close = text:find(")", at + 5, true)
            if close ~= nil and trim(text:sub(close + 1)) == "" then
                return text:sub(1, at - 1)
            end
            start = at + 1
        end
    end

    -- Whether a character may stand in a `:::class` suffix's name.
    local function treeview_class_char(ch)
        return ch ~= "" and ch:match("^[A-Za-z0-9_.%-]$") ~= nil
    end

    -- The text a node's trailing `:::class` suffix leaves: the suffix dropped
    -- where the line writes it at its end, the text unchanged where it does not.
    local function treeview_drop_class(text)
        local at = #text
        while at >= 1 and treeview_class_char(text:sub(at, at)) do
            at = at - 1
        end
        if at == #text or at < 3 or text:sub(at - 2, at) ~= ":::" then
            return text
        end
        return text:sub(1, at - 3)
    end

    -- One node line split into its label and its description: the `## text` after
    -- the label rides the row under it, the `:::class` and `icon(name)` suffixes
    -- accept and draw nothing, and a quoted label loses its quotes. A line with no
    -- label left, or one that opens a foreign shape's brackets, answers `bad`.
    local function treeview_node_of(text)
        local rest = trim(text)
        local desc = ""
        local marked = rest:find("##", 1, true)
        if marked ~= nil then
            desc = trim(rest:sub(marked + 2))
            rest = trim(rest:sub(1, marked - 1))
        end
        local trimmed = rest
        while true do
            local before = trimmed
            trimmed = trim(treeview_drop_icon(trimmed))
            trimmed = trim(treeview_drop_class(trimmed))
            if trimmed == before then
                break
            end
        end
        local label = trimmed
        local quoted = trimmed:match('^"([^"]*)"$')
        if quoted ~= nil then
            label = quoted
        end
        if label == "" then
            return { bad = true }
        end
        local lead = label:sub(1, 2)
        if lead == "((" or lead == "{{" or lead == ")(" or lead == "))" then
            return { bad = true }
        end
        return { label = label, desc = desc }
    end

    -- One line of a box-drawing input: the depth its connector column names and the
    -- node text after the connector. `nil` answers a line that carries no
    -- connector. The depth is the prefix's byte length over four, truncated, plus
    -- one — the way the Nushell reader counts the column, where a rail cell stands
    -- three bytes tall and a blank cell one.
    local function treeview_boxed_of(text)
        local cells = clusters(text)
        local at = 1
        local deep = 0
        while at + 3 <= #cells do
            local cell = cells[at]
            local rail = cell == "│" or cell == "┃" or cell == " "
            if rail
                and cells[at + 1] == " "
                and cells[at + 2] == " "
                and cells[at + 3] == " "
            then
                deep = deep + #cell + 3
                at = at + 4
            else
                break
            end
        end
        local connector = cells[at]
        if connector ~= "├" and connector ~= "└" and connector ~= "┣" and connector ~= "┗" then
            return nil
        end
        at = at + 1
        local dashes = 0
        while cells[at] == "─" or cells[at] == "━" do
            dashes = dashes + 1
            at = at + 1
        end
        if dashes == 0 or at > #cells then
            return nil
        end
        return {
            depth = math.floor(deep / 4) + 1,
            text = trim(table.concat(cells, "", at, #cells)),
        }
    end

    -- The record a treeView block declares: its nodes in declaration order, each
    -- with the label and description it draws, the depth it sits at, the index of
    -- its parent, and whether a later sibling stands at its level. Both input modes
    -- build the one record: the indentation mode reads depth from the relative
    -- indentation (tabs expanded first), the box-drawing mode from the connector
    -- column.
    local function parse_treeview(content)
        local stripped = strip_frontmatter(content)
        local dropped = #lines_of(content) - #lines_of(stripped)
        local body = {}
        for index, line in ipairs(lines_of(stripped)) do
            local raw = trim_right((line:gsub("\t", "    ")))
            local text = trim(raw)
            if text ~= "" and text:sub(1, 2) ~= "%%" then
                body[#body + 1] = { line = index + dropped, raw = raw, text = text }
            end
        end
        if #body == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local head = body[1]
        local family = first_word(head.text)
        if family ~= "treeView" and family ~= "treeView-beta" then
            error(string.format("  line %d: %s\n  why: unknown family", head.line, family), 0)
        end
        if #body == 1 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared", head.line, head.text
            ), 0)
        end
        local base = nil
        for index = 2, #body do
            local indent = #body[index].raw - #body[index].text
            if base == nil or indent < base then
                base = indent
            end
        end
        local rows = {}
        for index = 2, #body do
            local row = body[index]
            rows[#rows + 1] = {
                line = row.line,
                text = row.text,
                indent = (#row.raw - #row.text) - base,
                full = row.raw:sub(base + 1),
            }
        end
        local boxed = false
        for _, row in ipairs(rows) do
            if treeview_boxed_of(row.full) ~= nil then
                boxed = true
                break
            end
        end
        local nodes = {}
        local indents = {}
        local step = 0
        for _, row in ipairs(rows) do
            local line = row.line
            local text = row.text
            local depth = 0
            local written = text
            if boxed then
                local parsed = treeview_boxed_of(row.full)
                if parsed == nil then
                    if #nodes > 0 then
                        error(string.format(
                            "  line %d: %s\n  why: not a recognizable %s statement",
                            line, text, family
                        ), 0)
                    end
                else
                    depth = parsed.depth
                    written = parsed.text
                end
            end
            local node = treeview_node_of(written)
            if node.bad then
                error(string.format(
                    "  line %d: %s\n  why: not a recognizable %s statement",
                    line, text, family
                ), 0)
            end
            local label = node.label
            local jumped = false
            if #nodes == 0 then
                depth = 0
                indents = { row.indent }
            elseif not boxed then
                local last = indents[#indents]
                if row.indent > last then
                    if step == 0 then
                        step = row.indent - last
                    end
                    jumped = (row.indent - last) ~= step
                    depth = #indents
                    indents[#indents + 1] = row.indent
                elseif row.indent == last then
                    depth = #indents - 1
                else
                    local held = nil
                    for at, one in ipairs(indents) do
                        if one == row.indent then
                            held = at - 1
                        end
                    end
                    if held == nil then
                        jumped = true
                    else
                        depth = held
                        local kept = {}
                        for at = 1, depth + 1 do
                            kept[at] = indents[at]
                        end
                        indents = kept
                    end
                end
            end
            if jumped then
                error(string.format(
                    "  line %d: %s\n  why: the node %s jumps more than one level",
                    line, text, label
                ), 0)
            end
            local prev = 0
            if #nodes > 0 then
                prev = nodes[#nodes].depth
            end
            if #nodes > 0 and depth > prev + 1 then
                error(string.format(
                    "  line %d: %s\n  why: the node %s jumps more than one level",
                    line, text, label
                ), 0)
            end
            local parent = -1
            if depth > 0 then
                for at, one in ipairs(nodes) do
                    if one.depth == depth - 1 then
                        parent = at - 1
                    end
                end
            end
            nodes[#nodes + 1] = {
                label = label,
                desc = node.desc,
                depth = depth,
                parent = parent,
            }
        end
        local later = {}
        for index, one in ipairs(nodes) do
            local next_depth = nil
            for at = index + 1, #nodes do
                if nodes[at].depth <= one.depth then
                    next_depth = nodes[at].depth
                    break
                end
            end
            later[index] = next_depth ~= nil and next_depth == one.depth
        end
        for index, one in ipairs(nodes) do
            one.later = later[index]
        end
        return { nodes = nodes, family = family }
    end

    -- The rows one tree draws: the root bare, then one row per node in declaration
    -- order, its ancestor rails and its `├─ ` or `└─ ` connector before the label
    -- the width leaves room for, and a description's own row under its label where
    -- the node carries one.
    local function treeview_lines(plan, width)
        local nodes = plan.nodes
        local out = {}
        for _, held in ipairs(nodes) do
            local depth = held.depth
            local chain = {}
            local at = held.parent
            while at > 0 do
                table.insert(chain, 1, at)
                at = nodes[at + 1].parent
            end
            local rails = ""
            for _, one in ipairs(chain) do
                if nodes[one + 1].later then
                    rails = rails .. "│ "
                else
                    rails = rails .. "  "
                end
            end
            local prefix = rails
            if depth > 0 then
                if held.later then
                    prefix = prefix .. "├─ "
                else
                    prefix = prefix .. "└─ "
                end
            end
            -- The room the width leaves the label: the prefix spends its own byte
            -- length, the way the Nushell reader prices it — a rail cell is three
            -- bytes wide there.
            local room = math.max(width - #prefix, 1)
            out[#out + 1] = prefix .. label_cut(held.label, room)
            if held.desc ~= "" then
                local pad = rails
                if depth > 0 then
                    pad = pad .. "   "
                end
                local dro = math.max(width - #pad, 1)
                out[#out + 1] = pad .. label_cut(held.desc, dro)
            end
        end
        return out
    end

    -- The card for a treeView block: one row per node, each held to the width, and
    -- the verbatim source for a block this renderer does not accept — the parse
    -- throws at the line it rejects.
    local function render_treeview(content, width)
        local ok, plan = pcall(parse_treeview, content)
        if not ok then
            return fallback_card(content, width)
        end
        local out = {}
        for index, row in ipairs(treeview_lines(plan, width)) do
            out[index] = flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end

    return parse_treeview, render_treeview
end)()

-- ─── kanban ─────────────────────────────────────────────────────────────────

LATE.parse_kanban, LATE.render_kanban = (function()
    -- The text a column or card line's trailing `@{ ... }` metadata leaves: the
    -- block dropped where the line writes it at its end, the text unchanged where
    -- it does not.
    local function kanban_drop_meta(text)
        local written = trim(text)
        if written:sub(-1) ~= "}" then
            return written
        end
        local at = 1
        while true do
            local found = written:find("@{", at, true)
            if found == nil then
                return written
            end
            local body = written:sub(found + 2, #written - 1)
            if body:find("}", 1, true) == nil then
                return trim(written:sub(1, found - 1))
            end
            at = found + 1
        end
    end

    -- One column or card line: its `@{ key: value, ... }` suffix accepts and draws
    -- nothing, a quoted text loses its quotes and `id["Label"]` draws its label.
    -- `bad` answers a line with no label left, or one that opens a foreign shape's
    -- brackets.
    local function kanban_node_of(text)
        local written = kanban_drop_meta(text)
        local quoted = written:match('^"([^"]*)"$')
        if quoted ~= nil then
            if quoted == "" then
                return { bad = true }
            end
            return { label = quoted }
        end
        local _, label = written:match('^([A-Za-z0-9_.%-]+)%["([^"]*)"%]$')
        if label ~= nil then
            return { label = label }
        end
        if written == "" then
            return { bad = true }
        end
        local lead = written:sub(1, 2)
        for _, form in ipairs({ "((", "{{", ")(", "))", "[[", "[(", "[/", "[\\" }) do
            if lead == form then
                return { bad = true }
            end
        end
        return { label = written }
    end

    -- The record a kanban block declares: its columns in declaration order, each
    -- with the card texts it carries in authored order. Depth-1 lines name the
    -- columns and deeper lines the cards of the column before them; a card that
    -- lands off its column's one nesting level rejects.
    local function parse_kanban(content)
        local stripped = strip_frontmatter(content)
        local dropped = #lines_of(content) - #lines_of(stripped)
        local body = {}
        for index, line in ipairs(lines_of(stripped)) do
            local raw = trim_right((line:gsub("\t", "    ")))
            local text = trim(raw)
            if text ~= "" and text:sub(1, 2) ~= "%%" then
                body[#body + 1] = {
                    line = index + dropped,
                    indent = #raw - #text,
                    text = text,
                }
            end
        end
        if #body == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local head = body[1]
        local family = first_word(head.text)
        if family ~= "kanban" then
            error(string.format("  line %d: %s\n  why: unknown family", head.line, family), 0)
        end
        if #body == 1 then
            error(string.format(
                "  line %d: %s\n  why: no nodes declared", head.line, head.text
            ), 0)
        end
        local base = nil
        for index = 2, #body do
            if base == nil or body[index].indent < base then
                base = body[index].indent
            end
        end
        local columns = {}
        local step = 0
        for index = 2, #body do
            local row = body[index]
            local line = row.line
            local text = row.text
            local indent = row.indent - base
            local node = kanban_node_of(text)
            if node.bad then
                error(string.format(
                    "  line %d: %s\n  why: not a recognizable %s statement",
                    line, text, family
                ), 0)
            end
            local label = node.label
            if indent == 0 then
                columns[#columns + 1] = { name = label, cards = {} }
            elseif #columns == 0 then
                error(string.format(
                    "  line %d: %s\n  why: the card %s jumps more than one level",
                    line, text, label
                ), 0)
            else
                if step == 0 then
                    step = indent
                end
                if indent ~= step then
                    error(string.format(
                        "  line %d: %s\n  why: the card %s jumps more than one level",
                        line, text, label
                    ), 0)
                end
                local held = columns[#columns]
                held.cards[#held.cards + 1] = label
            end
        end
        return { columns = columns }
    end

    -- Every line one column box carries: its name and its cards.
    local function kanban_texts_of(column)
        local texts = { column.name }
        for _, card in ipairs(column.cards) do
            texts[#texts + 1] = card
        end
        return texts
    end

    -- The longest line one column carries, its name or any of its cards.
    local function kanban_longest(plan)
        local longest = 1
        for _, column in ipairs(plan.columns) do
            for _, text in ipairs(kanban_texts_of(column)) do
                local span = cell_length(text)
                if span > longest then
                    longest = span
                end
            end
        end
        return longest
    end

    -- The span one column box draws at the label budget `cut`: its longest line and
    -- a blank either side, never narrower than the narrowest box body.
    local function kanban_span(column, cut)
        local longest = 1
        for _, text in ipairs(kanban_texts_of(column)) do
            local span = cell_length(label_cut(text, cut))
            if span > longest then
                longest = span
            end
        end
        local body = math.max(longest + 2, FLOW_BODY_MIN)
        return body + 2
    end

    -- One card's lines at the label budget `cut`: the column boxes left to right,
    -- one blank between bands, each band as wide as the longest line its own column
    -- carries, the column name the title row and one member row per card under it.
    local function kanban_lines(plan, cut)
        local total = #plan.columns - 1
        for _, column in ipairs(plan.columns) do
            total = total + kanban_span(column, cut)
        end
        local height = 1
        for _, column in ipairs(plan.columns) do
            local tall = 3 + #column.cards
            if tall > height then
                height = tall
            end
        end
        local grid = grid_new(height, total)
        local left = 0
        for _, column in ipairs(plan.columns) do
            local span = kanban_span(column, cut)
            local rows = {}
            for _, card in ipairs(column.cards) do
                rows[#rows + 1] = { kind = "text", text = label_cut(card, span - 4) }
            end
            grid = flow_rows_box(
                grid, left, 0, span, label_cut(column.name, span - 4), rows, false, total
            )
            left = left + span + 1
        end
        local out = {}
        for _, row in ipairs(grid) do
            out[#out + 1] = trim_right(table.concat(row))
        end
        while #out > 0 and out[#out] == "" do
            table.remove(out)
        end
        return out
    end

    -- Whether every line of a drawing fits the card after its trailing blanks drop.
    local function kanban_lines_fit(lines, width)
        for _, row in ipairs(lines) do
            if cell_length(trim_right(row)) > width then
                return false
            end
        end
        return true
    end

    -- The card for a kanban block: the label budget shrunk until the drawing fits
    -- the card, every line held to the width, and the verbatim source for a block
    -- this renderer does not accept — the parse throws at the line it rejects.
    local function render_kanban(content, width)
        local ok, plan = pcall(parse_kanban, content)
        if not ok then
            return fallback_card(content, width)
        end
        local cut = kanban_longest(plan)
        local lines = kanban_lines(plan, cut)
        while not kanban_lines_fit(lines, width) and cut > 1 do
            cut = cut - 1
            lines = kanban_lines(plan, cut)
        end
        local out = {}
        for index, row in ipairs(lines) do
            out[index] = flow_line_fit(row, width)
        end
        return table.concat(out, "\n")
    end

    return parse_kanban, render_kanban
end)()

-- ─── families ───────────────────────────────────────────────────────────────

-- The renderer each family draws with, keyed by the first token of a block's
-- first statement. Every family the manifest declares names one here; a family
-- the table does not name draws the verbatim fallback card in the preview and is
-- the tool's to reject.
local FAMILIES = {
    ["graph"] = render_flowchart,
    ["flowchart"] = render_flowchart,
    ["swimlane"] = render_flowchart,
    ["usecase"] = render_flowchart,
    ["architecture"] = render_flowchart,
    ["architecture-beta"] = render_flowchart,
    ["agentflow"] = render_flowchart,
    ["agentflow-beta"] = render_flowchart,
    ["block"] = render_block,
    ["block-beta"] = render_block,
    ["stateDiagram"] = render_flowchart,
    ["stateDiagram-v2"] = render_flowchart,
    ["classDiagram"] = render_class,
    ["classDiagram-v2"] = render_class,
    ["erDiagram"] = LATE.render_er,
    ["requirementDiagram"] = LATE.render_requirement,
    ["C4Context"] = LATE.render_c4,
    ["C4Container"] = LATE.render_c4,
    ["C4Component"] = LATE.render_c4,
    ["C4Dynamic"] = LATE.render_c4,
    ["C4Deployment"] = LATE.render_c4,
    ["mindmap"] = LATE.render_mindmap,
    ["gitGraph"] = LATE.render_gitgraph,
    ["gitgraph"] = LATE.render_gitgraph,
    ["timeline"] = LATE.render_timeline,
    ["treeView"] = LATE.render_treeview,
    ["treeView-beta"] = LATE.render_treeview,
    ["kanban"] = LATE.render_kanban,
    ["sequenceDiagram"] = LATE.render_sequence,
    ["sequence"] = LATE.render_sequence,
    ["pie"] = LATE.render_pie,
}

-- The card for `content` at `width`. The first statement's first token names the
-- family; a family the plugin does not know draws the source as it arrived, as
-- does a block whose own renderer answers the fallback.
local function render(content, width)
    local draw_width = normalize_width(width)
    local statements = family_statements(content)
    local family = ""
    if #statements > 0 then
        family = first_word(statements[1].statement)
    end
    local draw = FAMILIES[family] or fallback_card
    return draw(content, draw_width)
end

-- ─── tools ──────────────────────────────────────────────────────────────────

-- The parse each declared family runs at the tool boundary: a block a family
-- rejects fails the call, so the model reads the reason instead of a preview it
-- cannot see through.
local PARSERS = {
    ["graph"] = parse_flowchart,
    ["flowchart"] = parse_flowchart,
    ["swimlane"] = parse_flowchart,
    ["usecase"] = parse_flowchart,
    ["architecture"] = parse_flowchart,
    ["architecture-beta"] = parse_flowchart,
    ["agentflow"] = parse_flowchart,
    ["agentflow-beta"] = parse_flowchart,
    ["block"] = parse_block,
    ["block-beta"] = parse_block,
    ["stateDiagram"] = parse_flowchart,
    ["stateDiagram-v2"] = parse_flowchart,
    ["classDiagram"] = parse_class,
    ["classDiagram-v2"] = parse_class,
    ["erDiagram"] = LATE.parse_er,
    ["requirementDiagram"] = LATE.parse_requirement,
    ["C4Context"] = LATE.parse_c4,
    ["C4Container"] = LATE.parse_c4,
    ["C4Component"] = LATE.parse_c4,
    ["C4Dynamic"] = LATE.parse_c4,
    ["C4Deployment"] = LATE.parse_c4,
    ["mindmap"] = LATE.parse_mindmap,
    ["gitGraph"] = LATE.parse_gitgraph,
    ["gitgraph"] = LATE.parse_gitgraph,
    ["timeline"] = LATE.parse_timeline,
    ["treeView"] = LATE.parse_treeview,
    ["treeView-beta"] = LATE.parse_treeview,
    ["kanban"] = LATE.parse_kanban,
    ["sequenceDiagram"] = LATE.parse_sequence,
    ["sequence"] = LATE.parse_sequence,
    ["pie"] = LATE.parse_pie,
}

-- The declared tool: the source is the whole argument. The family's parse throws
-- with the offending statement's line and the reason; this boundary catches that
-- throw and fails the call with the block's first statement above them, so the
-- model reads the rejection; a drawable block answers the fixed record. The call
-- has no side effect; the card is the preview's contract.
function render_mermaid(content)
    local statements = family_statements(content)
    local header = ""
    if #statements > 0 then
        header = statements[1].statement
    end
    local ok, failure = pcall(function()
        if #statements == 0 then
            error("  line 1\n  why: empty source", 0)
        end
        local first = statements[1]
        local family = first_word(first.statement)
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
    return render(content, read_width())
end
