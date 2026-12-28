local All = {}
local Auto = Enum.AutomaticSize
local Face = Font.new("rbxasset://fonts/families/SourceSansPro.json")
local Kinds = {
	{ "Y", Auto.Y, UDim2.fromOffset(90, 0) }, { "XY", Auto.XY, UDim2.fromOffset(0, 0) }, { "Low", Auto.None, UDim2.fromOffset(90, 40) },
}
for _, scale in { 1 } do
	for _, height in { 0.8, 1.08, 1.25, 1.5 } do
		for _, size in { 14, 15, 17, 20 } do
			for _, kind in Kinds do
				for _, text in { { "Wrap", "Three words to some lines of it", true }, { "Break", "One\nTwo\nThree", false }, { "BreakWrap", "One\nTwo", true }, { "Rich", "One\n<b>Two</b>\nThree", true } } do
					local root = Instance.new("Frame")
					root.Name = `S{scale * 10}H{height * 100}T{size}{kind[1]}{text[1]}`
					root.Size = UDim2.fromOffset(400, 300)
					local grow = Instance.new("UIScale")
					grow.Scale = scale
					grow.Parent = root
					local label = Instance.new("TextLabel")
					label.Name = "L"
					label.AutomaticSize = kind[2]
					label.Size = kind[3]
					label.TextSize = size
					label.FontFace = Face
					label.LineHeight = height
					label.RichText = text[1] == "Rich"
					label.TextWrapped = text[3]
					label.Text = text[2]
					label.Parent = root
					root.Parent = Gui
					table.insert(All, root)
				end
			end
		end
	end
end
for _ = 1, 4 do task.wait() end
for _, root in All do
	local l = root.L
	print(string.format("%s: %.4f %.4f %.4f %.4f %s", root.Name, l.AbsoluteSize.X, l.AbsoluteSize.Y, l.TextBounds.X, l.TextBounds.Y, tostring(l.TextFits)))
end
