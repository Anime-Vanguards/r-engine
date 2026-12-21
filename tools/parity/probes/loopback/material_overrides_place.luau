-- parity: loopback project=material-overrides
-- The material overrides a place saves (BrickName "Meadow", GrassName "Nowhere") read with GetBaseMaterialOverride on the server and
-- on a client that joined it, and whether an override, a variant's name and a variant either side changes reach the other.
local Service = game:GetService("MaterialService")
local function Print(Name)
	local Parts = {}
	for _, Material in { Enum.Material.Brick, Enum.Material.Grass, Enum.Material.Slate } do
		table.insert(Parts, `{Material.Name} [{Service:GetBaseMaterialOverride(Material)}]`)
	end
	local Meadow = Service:GetMaterialVariant(Enum.Material.Brick, "Meadow")
	local Moor = Service:GetMaterialVariant(Enum.Material.Brick, "Moor")
	print(`{Name}: {table.concat(Parts, " ")} Meadow {Meadow ~= nil} Moor {Moor ~= nil}`)
end
local function Wait()
	for _ = 1, 30 do
		task.wait()
	end
end

Print("from the place")
P.meet("placed")
--- server
Service:SetBaseMaterialOverride(Enum.Material.Slate, "ByServer")
Service:SetBaseMaterialOverride(Enum.Material.Grass, "Grass")
Wait()
P.meet("server wrote")
Print("after the server's writes")
P.meet("client wrote")
Wait()
Print("after the client's writes")
Service:SetBaseMaterialOverride(Enum.Material.Slate, "Slate")
Service:GetMaterialVariant(Enum.Material.Brick, "Meadow").Name = "Moor"
Wait()
P.meet("server wrote again")
Print("after the server's second writes")
--- client
P.meet("server wrote")
Wait()
Print("after the server's writes")
Service:SetBaseMaterialOverride(Enum.Material.Brick, "ByClient")
Service:SetBaseMaterialOverride(Enum.Material.Slate, "ByClient")
Wait()
Print("after the client's writes")
P.meet("client wrote")
P.meet("server wrote again")
Wait()
Print("after the server's second writes")
