-- A small JSON codec for the teams plugin: the pane state file and the muxer
-- answers are JSON, and the Lua sandbox gives a script no JSON reader.
--
-- One null token travels by reference: `decode` answers `JSON.null` for a JSON
-- null and `encode` writes that token back as `null`. An empty table encodes as
-- `[]`, the Lua declaration face's own rule: Lua draws no line between the empty
-- list and the empty record.

local JSON = {}

-- The one token for JSON null: a table of its own, so no JSON value equals it
-- by accident.
local NULL = {}

JSON.null = NULL

local DECODE_ESCAPES = {
    ['"'] = '"',
    ["\\"] = "\\",
    ["/"] = "/",
    ["b"] = "\b",
    ["f"] = "\f",
    ["n"] = "\n",
    ["r"] = "\r",
    ["t"] = "\t",
}

local ENCODE_ESCAPES = {
    ['"'] = '\\"',
    ["\\"] = "\\\\",
    ["\b"] = "\\b",
    ["\f"] = "\\f",
    ["\n"] = "\\n",
    ["\r"] = "\\r",
    ["\t"] = "\\t",
}

-- ─── decode ─────────────────────────────────────────────────────────────────

local function fail(why, at)
    error(string.format("invalid JSON at byte %d: %s", at or 0, why), 0)
end

local parse_value

-- The text from `at` with its leading JSON whitespace dropped.
local function skip_space(text, at)
    local _, stop = text:find("^[ \t\r\n]*", at)
    return stop + 1
end

local function parse_string(text, at)
    local out = {}
    local index = at + 1
    while true do
        local ch = text:sub(index, index)
        if ch == "" then
            fail("the string is not closed", at)
        end
        if ch == '"' then
            return table.concat(out), index + 1
        end
        if ch == "\\" then
            local escape = text:sub(index + 1, index + 1)
            if escape == "u" then
                local code = tonumber(text:sub(index + 2, index + 5), 16)
                if code == nil then
                    fail("a bad unicode escape", index)
                end
                if code >= 0xD800 and code <= 0xDBFF then
                    local low = tonumber(text:sub(index + 8, index + 11), 16)
                    if low == nil or low < 0xDC00 or low > 0xDFFF then
                        fail("an unpaired unicode surrogate", index)
                    end
                    code = 0x10000 + (code - 0xD800) * 0x400 + (low - 0xDC00)
                    index = index + 6
                end
                out[#out + 1] = utf8.char(code)
                index = index + 6
            else
                local decoded = DECODE_ESCAPES[escape]
                if decoded == nil then
                    fail("an unknown escape", index)
                end
                out[#out + 1] = decoded
                index = index + 2
            end
        else
            out[#out + 1] = ch
            index = index + 1
        end
    end
end

local function parse_number(text, at)
    local literal = text:match("^-?%d+%.?%d*[eE]?[+-]?%d*", at)
    if literal == nil then
        fail("a number is missing", at)
    end
    local value = tonumber(literal)
    if value == nil then
        fail("a malformed number", at)
    end
    return value, at + #literal
end

local function parse_list(text, at)
    local out = {}
    local index = skip_space(text, at + 1)
    if text:sub(index, index) == "]" then
        return out, index + 1
    end
    while true do
        local value
        value, index = parse_value(text, index)
        out[#out + 1] = value
        index = skip_space(text, index)
        local ch = text:sub(index, index)
        if ch == "]" then
            return out, index + 1
        end
        if ch ~= "," then
            fail("a list needs `,` or `]`", index)
        end
        index = skip_space(text, index + 1)
    end
end

local function parse_object(text, at)
    local out = {}
    local index = skip_space(text, at + 1)
    if text:sub(index, index) == "}" then
        return out, index + 1
    end
    while true do
        if text:sub(index, index) ~= '"' then
            fail("an object key must be a string", index)
        end
        local key
        key, index = parse_string(text, index)
        index = skip_space(text, index)
        if text:sub(index, index) ~= ":" then
            fail("an object key needs `:`", index)
        end
        local value
        value, index = parse_value(text, skip_space(text, index + 1))
        out[key] = value
        index = skip_space(text, index)
        local ch = text:sub(index, index)
        if ch == "}" then
            return out, index + 1
        end
        if ch ~= "," then
            fail("an object needs `,` or `}`", index)
        end
        index = skip_space(text, index + 1)
    end
end

parse_value = function(text, at)
    local ch = text:sub(at, at)
    if ch == "{" then
        return parse_object(text, at)
    end
    if ch == "[" then
        return parse_list(text, at)
    end
    if ch == '"' then
        return parse_string(text, at)
    end
    if text:sub(at, at + 3) == "true" then
        return true, at + 4
    end
    if text:sub(at, at + 4) == "false" then
        return false, at + 5
    end
    if text:sub(at, at + 3) == "null" then
        return NULL, at + 4
    end
    return parse_number(text, at)
end

local function decode(text)
    local at = skip_space(text, 1)
    local value, stop = parse_value(text, at)
    if skip_space(text, stop) <= #text then
        fail("text follows the JSON value", stop)
    end
    return value
end

-- ─── encode ─────────────────────────────────────────────────────────────────

local function quote(text)
    local escaped = text:gsub('[%c"\\]', function(ch)
        return ENCODE_ESCAPES[ch] or string.format("\\u%04x", ch:byte())
    end)
    return '"' .. escaped .. '"'
end

local function number_text(value)
    if value ~= value or value == math.huge or value == -math.huge then
        error("a non-finite number has no JSON form", 0)
    end
    if math.type(value) == "integer" then
        return tostring(value)
    end
    return string.format("%.17g", value)
end

-- Whether `value` is a list: every key is an integer from 1 to its length.
local function is_list(value)
    local count = 0
    for key in pairs(value) do
        if math.type(key) ~= "integer" or key < 1 then
            return false
        end
        count = count + 1
    end
    return count == #value
end

local encode_value

local function encode_list(value, out)
    out[#out + 1] = "["
    for index = 1, #value do
        if index > 1 then
            out[#out + 1] = ","
        end
        encode_value(value[index], out)
    end
    out[#out + 1] = "]"
end

local function encode_object(value, out)
    local keys = {}
    for key in pairs(value) do
        if type(key) ~= "string" then
            error("a JSON object key must be a string", 0)
        end
        keys[#keys + 1] = key
    end
    table.sort(keys)
    out[#out + 1] = "{"
    for index, key in ipairs(keys) do
        if index > 1 then
            out[#out + 1] = ","
        end
        out[#out + 1] = quote(key)
        out[#out + 1] = ":"
        encode_value(value[key], out)
    end
    out[#out + 1] = "}"
end

encode_value = function(value, out)
    if value == NULL then
        out[#out + 1] = "null"
        return
    end
    local kind = type(value)
    if kind == "nil" then
        out[#out + 1] = "null"
    elseif kind == "boolean" then
        out[#out + 1] = tostring(value)
    elseif kind == "number" then
        out[#out + 1] = number_text(value)
    elseif kind == "string" then
        out[#out + 1] = quote(value)
    elseif kind == "table" then
        if is_list(value) then
            encode_list(value, out)
        else
            encode_object(value, out)
        end
    else
        error("a " .. kind .. " has no JSON form", 0)
    end
end

local function encode(value)
    local out = {}
    encode_value(value, out)
    return table.concat(out)
end

return {
    null = NULL,
    decode = decode,
    encode = encode,
}
