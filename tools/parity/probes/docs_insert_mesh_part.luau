-- InsertService:CreateMeshPartAsync as Roblox's reference states it (expected/docs_insert_mesh_part.txt names the page): "It throws
-- errors if creation fails", here for an id that names no mesh
-- members: InsertService:CreateMeshPartAsync
local Insert = game:GetService("InsertService")
local Ok = pcall(Insert.CreateMeshPartAsync, Insert, "rbxassetid://0", Enum.CollisionFidelity.Box, Enum.RenderFidelity.Automatic)
print("no-mesh-raises " .. tostring(not Ok))
