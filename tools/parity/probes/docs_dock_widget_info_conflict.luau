-- DockWidgetPluginGuiInfo.new as Roblox's reference states it (expected/docs_dock_widget_info_conflict.txt names the page): "The main
-- constructor function", its parameters in the page's order (InitialDockState, InitialEnabled, InitialEnabledShouldOverrideRestore,
-- FloatingXSize, FloatingYSize, MinWidth, MinHeight), each read back as the field of its name; a parameter left out takes the
-- page's default: InitialEnabled and InitialEnabledShouldOverrideRestore false, the sizes 0. An older measurement (proxy_values.luau)
-- has a client refuse the fields' reads, so r-engine refuses them until Studio is recorded
-- members: DockWidgetPluginGuiInfo.new, DockWidgetPluginGuiInfo.InitialEnabled, DockWidgetPluginGuiInfo.InitialEnabledShouldOverrideRestore
-- members: DockWidgetPluginGuiInfo.FloatingXSize, DockWidgetPluginGuiInfo.FloatingYSize, DockWidgetPluginGuiInfo.MinWidth, DockWidgetPluginGuiInfo.MinHeight
local FIELDS = { "InitialEnabled", "InitialEnabledShouldOverrideRestore", "FloatingXSize", "FloatingYSize", "MinWidth", "MinHeight" }
local function Show(Label, ...)
	local Ok, Info = pcall(DockWidgetPluginGuiInfo.new, ...)
	if not Ok then
		print(`{Label} error {P.err(Info)}`)
		return
	end
	local Read = {}
	for _, Field in FIELDS do
		local Reads, Value = pcall(function()
			return Info[Field]
		end)
		table.insert(Read, `{Field} {if Reads then Value else "error"}`)
	end
	print(`{Label} {typeof(Info)} {table.concat(Read, ", ")}`)
end
Show("all", Enum.InitialDockState.Float, true, false, 200, 300, 150, 120)
Show("override", Enum.InitialDockState.Left, false, true, 640, 480, 320, 240)
Show("some", Enum.InitialDockState.Float, true, true, 250)
Show("none")
