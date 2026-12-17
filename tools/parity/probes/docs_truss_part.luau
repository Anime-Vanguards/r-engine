-- TrussPart as Roblox's reference states it (expected/docs_truss_part.txt names the page): Style takes the three
-- Enum.Style options, and the part "must be 2*2*n studs where n is a multiple of 2 with a maximum of 512"
-- (a TrussPart's odd size: docs_truss_part_conflict.luau)
-- members: BasePart.Size
-- not counted (only type, existence, no-error or a read-back): TrussPart.Style
local Truss = Instance.new("TrussPart")
print("classname " .. Truss.ClassName .. " " .. tostring(Truss:IsA("BasePart")))
print("style-type " .. typeof(Truss.Style) .. " " .. tostring(Truss.Style.EnumType == Enum.Style))
for _, Style in { Enum.Style.AlternatingSupports, Enum.Style.BridgeStyleSupports, Enum.Style.NoSupports } do
	Truss.Style = Style
	print("style " .. Style.Name .. " " .. Truss.Style.Name .. " " .. P.num(Truss.Style.Value))
end
local function Check(Label, Size)
	Truss.Size = Size
	local S = Truss.Size
	print(Label .. " x-y " .. P.nums(S.X, S.Y) .. " even-n " .. tostring(S.Z % 2 == 0) .. " within-max " .. tostring(S.Z >= 2 and S.Z <= 512))
end
Truss.Size = Vector3.new(2, 2, 10)
print("size-valid " .. P.nums(Truss.Size.X, Truss.Size.Y, Truss.Size.Z))
Truss.Size = Vector3.new(2, 2, 512)
print("size-max " .. P.nums(Truss.Size.X, Truss.Size.Y, Truss.Size.Z))
Check("size-wide", Vector3.new(6, 4, 8))
Check("size-long", Vector3.new(2, 2, 1000))
