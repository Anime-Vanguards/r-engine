-- TextService:GetTextBoundsAsync of one text in every face of each family the Font datatype's reference lists (plus GothamSSm,
-- Arial and LegacyArimo): each of the nine FontWeights, Normal and Italic, at sizes 20 and 48, width 0 (no wrapping). A face a
-- family lacks prints what the call answers (the nearest face's size, or its error). Captured on a server.
local TextService = game:GetService("TextService")
local Families = { "AccanthisADFStd", "AmaticSC", "Arimo", "Balthazar", "Bangers", "BuilderExtended", "BuilderMono", "BuilderSans", "ComicNeueAngular", "Creepster", "DenkOne", "Fondamento", "FredokaOne", "GrenzeGotisch", "Guru", "HighwayGothic", "Inconsolata", "IndieFlower", "JosefinSans", "Jura", "Kalam", "LegacyArial", "LuckiestGuy", "Merriweather", "Michroma", "Montserrat", "Nunito", "Oswald", "PatrickHand", "PermanentMarker", "PressStart2P", "Roboto", "RobotoCondensed", "RobotoMono", "RomanAntique", "Sarpanch", "SourceSansPro", "SpecialElite", "TitilliumWeb", "Ubuntu", "Zekton", "GothamSSm", "Arial", "LegacyArimo" }
local Text = "Hamburgevons 0123, AW To.ji!"
local Weights = Enum.FontWeight:GetEnumItems()
table.sort(Weights, function(A, B)
	return A.Value < B.Value
end)
for _, Family in Families do
	for _, Weight in Weights do
		for _, Style in { Enum.FontStyle.Normal, Enum.FontStyle.Italic } do
			local Sizes = {}
			for _, Size in { 20, 48 } do
				local Params = Instance.new("GetTextBoundsParams")
				Params.Text, Params.Font, Params.Size, Params.Width = Text, Font.new(`rbxasset://fonts/families/{Family}.json`, Weight, Style), Size, 0
				local Ok, Bounds = pcall(function()
					return TextService:GetTextBoundsAsync(Params)
				end)
				table.insert(Sizes, if Ok then `{Size}: {P.f32(Bounds.X)} {P.f32(Bounds.Y)}` else `{Size}: error {P.err(Bounds)}`)
			end
			print(Family, Weight.Name, Style.Name, table.concat(Sizes, " | "))
		end
	end
end
