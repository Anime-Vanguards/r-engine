-- What Roblox's reference states of RenderFidelity written (expected/docs_mesh_part_conflict.txt names the page), kept
-- apart from docs_mesh_part.luau: an older measurement found a game script lacks the capability to write it, so
-- r-engine stays as it is until Studio is recorded.
-- members: MeshPart.RenderFidelity
local function Set(Object, Property, Value)
	pcall(function()
		(Object :: any)[Property] = Value
	end)
end
local Mesh = Instance.new("MeshPart")
local Source = Instance.new("MeshPart")
Set(Source, "RenderFidelity", Enum.RenderFidelity.Precise)
local Target = Instance.new("MeshPart")
Target:ApplyMesh(Source)
-- "It can be set to the possible values of the Enum.RenderFidelity enum"; ApplyMesh copies it
for _, Fidelity in { Enum.RenderFidelity.Precise, Enum.RenderFidelity.Performance, Enum.RenderFidelity.Automatic } do
	Set(Mesh, "RenderFidelity", Fidelity)
	print("render-fidelity " .. Fidelity.Name .. " " .. Mesh.RenderFidelity.Name)
end
print("apply-mesh-render-fidelity " .. Target.RenderFidelity.Name)
