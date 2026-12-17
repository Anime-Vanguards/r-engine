-- Font.fromEnum for every Enum.Font item but Unknown: the face each legacy font stands for (its family's asset, weight and
-- style), the table data/font-enums.json keeps.
for _, Item in Enum.Font:GetEnumItems() do
	if Item ~= Enum.Font.Unknown then
		local Ok, Face = pcall(Font.fromEnum, Item)
		if Ok then
			print(Item.Name, Face.Family, Face.Weight.Name, Face.Style.Name)
		else
			print(Item.Name, "error " .. P.err(Face))
		end
	end
end
