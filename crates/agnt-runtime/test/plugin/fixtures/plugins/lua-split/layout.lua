-- The sibling module the entry script requires: the state's `package.path` is
-- rooted at the plugin's own directory, so `require("layout")` finds this file.

local Layout = {}

function Layout.label()
    return "sibling module"
end

return Layout
