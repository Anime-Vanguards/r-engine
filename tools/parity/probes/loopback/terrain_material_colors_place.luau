-- parity: loopback terrain=colors
-- The colours a place saves in Terrain's MaterialColors, read on the server and on a client that joined it, and whether a colour
-- either side writes reaches the other.
local Terrain = workspace.Terrain :: any
local Shown = { "Grass", "Mud", "Pavement", "Slate" }
local function Print(Name)
	local Parts = {}
	for _, Material in Shown do
		local Color = Terrain:GetMaterialColor((Enum.Material :: any)[Material])
		table.insert(Parts, `{Material} {P.num(Color.R * 255)}, {P.num(Color.G * 255)}, {P.num(Color.B * 255)}`)
	end
	print(`{Name}: {table.concat(Parts, "; ")}`)
end
local function Wait()
	for _ = 1, 30 do
		task.wait()
	end
end

Print("from the place")
P.meet("placed")
--- server
Terrain:SetMaterialColor(Enum.Material.Grass, Color3.fromRGB(40, 50, 60))
Wait()
P.meet("server wrote")
Print("after the server's write of Grass")
P.meet("client wrote")
Wait()
Print("after the client's write of Slate and Grass")
Terrain:SetMaterialColor(Enum.Material.Mud, Color3.fromRGB(70, 80, 90))
Wait()
P.meet("server wrote again")
Print("after the server's write of Mud")
--- client
P.meet("server wrote")
Wait()
Print("after the server's write of Grass")
Terrain:SetMaterialColor(Enum.Material.Slate, Color3.fromRGB(100, 110, 120))
Terrain:SetMaterialColor(Enum.Material.Grass, Color3.fromRGB(130, 140, 150))
Wait()
Print("after the client's write of Slate and Grass")
P.meet("client wrote")
P.meet("server wrote again")
Wait()
Print("after the server's write of Mud")
