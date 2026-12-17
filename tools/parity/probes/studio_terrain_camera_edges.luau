-- What the reference leaves open for Workspace, Terrain and Camera (no expected file: Studio records it): reading the
-- Workspace properties that carry the PluginOrOpenCloud capability from a game script, the error a script's write to
-- FallHeightEnabled and Terrain gets, Workspace's enum defaults, Terrain's Decoration default, GrassLength out of range,
-- a resolution other than 4, mismatched WriteVoxels arrays, the error texts of the material colour and slot checks,
-- GetMaterialSlot on the reserved slots, CountCells after a fill, a new camera's defaults the page does not state,
-- ViewStretch beyond 2, CameraSubject set to nil (error or not), and WorldToViewportPoint's depth for a point ahead
-- members: Workspace.LuauTypeCheckMode, Workspace.PredictiveStreamingMode
-- members: Workspace.FallHeightEnabled, Workspace.Terrain, Workspace.AuthorityMode, Workspace.ClientAnimatorThrottling
-- members: Workspace.Retargeting, Workspace.AllowThirdPartySales, Terrain.Decoration, Terrain.GrassLength
-- members: Terrain:ReadVoxels, Terrain:WriteVoxels, Terrain:FillRegion, Terrain:GetMaterialColor, Terrain:SetMaterialSlot
-- members: Terrain:GetMaterialSlot, Terrain:ResetMaterialSlot, Terrain:CountCells, Camera.CameraType, Camera.FieldOfViewMode
-- members: Camera.OrthographicMode, Camera.OrthographicSize, Camera.HeadScale, Camera.ViewStretch
-- members: Camera.VRTiltAndRollEnabled, Camera.CameraSubject, Camera:WorldToViewportPoint
local Terrain = workspace.Terrain
local function Try(Label, Function)
	local Ok, Result = pcall(Function)
	if Ok then
		print(Label .. " ok " .. tostring(Result))
	else
		print(Label .. " error " .. P.err(Result))
	end
end
local function Cells(MinX, MinY, MinZ, MaxX, MaxY, MaxZ)
	return Region3.new(Vector3.new(MinX, MinY, MinZ) * 4, Vector3.new(MaxX, MaxY, MaxZ) * 4)
end

Try("luau-type-check-mode", function()
	return workspace.LuauTypeCheckMode.Name
end)
Try("predictive-streaming-mode", function()
	return workspace.PredictiveStreamingMode.Name
end)
Try("fall-height-enabled-write", function()
	workspace.FallHeightEnabled = false
end)
Try("terrain-write", function()
	workspace.Terrain = nil
end)
print("authority-mode " .. workspace.AuthorityMode.Name)
print("client-animator-throttling " .. workspace.ClientAnimatorThrottling.Name)
print("retargeting " .. workspace.Retargeting.Name)
print("allow-third-party-sales " .. tostring(workspace.AllowThirdPartySales))

print("decoration " .. tostring(Terrain.Decoration))
local GrassLength = Terrain.GrassLength
for _, Value in { 0, 2, 0.05 } do
	Try("grass-length-" .. Value, function()
		Terrain.GrassLength = Value
		return string.format("%.5f", Terrain.GrassLength)
	end)
end
pcall(function()
	Terrain.GrassLength = GrassLength
end)
Try("max-extents-write", function()
	Terrain.MaxExtents = Region3int16.new(Vector3int16.new(0, 0, 0), Vector3int16.new(1, 1, 1))
end)

Terrain:Clear()
Try("fill-region-resolution-2", function()
	Terrain:FillRegion(Cells(0, 100, 0, 1, 101, 1), 2, Enum.Material.Rock)
end)
Try("read-voxels-resolution-8", function()
	Terrain:ReadVoxels(Cells(0, 100, 0, 1, 101, 1), 8)
end)
Try("read-voxels-unaligned", function()
	Terrain:ReadVoxels(Region3.new(Vector3.new(1, 400, 0), Vector3.new(5, 404, 4)), 4)
end)
Try("read-voxels-too-large", function()
	Terrain:ReadVoxels(Region3.new(Vector3.zero, Vector3.new(1028, 512, 512)), 4)
end)
Try("write-voxels-mismatch", function()
	Terrain:WriteVoxels(Cells(0, 100, 0, 1, 101, 1), 4, { { { Enum.Material.Rock } }, { { Enum.Material.Rock } } }, { { { 1 } }, { { 1 } } })
end)
Try("material-color-air", function()
	Terrain:GetMaterialColor(Enum.Material.Air)
end)
Try("material-color-plastic", function()
	return Terrain:GetMaterialColor(Enum.Material.Plastic)
end)
Try("slot-get-0", function()
	return Terrain:GetMaterialSlot(0)
end)
Try("slot-get-1", function()
	return Terrain:GetMaterialSlot(1)
end)
Try("slot-get-64", function()
	return Terrain:GetMaterialSlot(64)
end)
Try("slot-set-1", function()
	Terrain:SetMaterialSlot(1, Enum.Material.Rock, "", Color3.new(1, 1, 1))
end)
Try("slot-set-air", function()
	Terrain:SetMaterialSlot(6, Enum.Material.Air, "", Color3.new(1, 1, 1))
end)
Try("slot-set-plastic", function()
	Terrain:SetMaterialSlot(6, Enum.Material.Plastic, "", Color3.new(1, 1, 1))
end)
Try("slot-set-missing-variant", function()
	Terrain:SetMaterialSlot(6, Enum.Material.Rock, "NoMaterialVariantHasThisName", Color3.new(1, 1, 1))
end)
Try("slot-reset-0", function()
	Terrain:ResetMaterialSlot(0)
end)
Try("slot-reset-unset", function()
	Terrain:ResetMaterialSlot(9)
end)
print("count-cells-empty " .. P.num(Terrain:CountCells()))
Terrain:FillRegion(Cells(0, 100, 0, 3, 101, 1), 4, Enum.Material.Rock)
print("count-cells-three " .. P.num(Terrain:CountCells()))
Terrain:Clear()

local Camera = Instance.new("Camera")
print("camera-type-default " .. Camera.CameraType.Name)
print("field-of-view-mode-default " .. Camera.FieldOfViewMode.Name)
print("orthographic-mode-default " .. Camera.OrthographicMode.Name)
print("orthographic-size-default " .. string.format("%.5f", Camera.OrthographicSize))
print("head-scale-default " .. string.format("%.5f", Camera.HeadScale))
print("view-stretch-default " .. string.format("%.5f", Camera.ViewStretch))
print("vr-tilt-and-roll-default " .. tostring(Camera.VRTiltAndRollEnabled))
for _, Value in { 3, 0.25, -1 } do
	Try("view-stretch-" .. Value, function()
		Camera.ViewStretch = Value
		return string.format("%.5f", Camera.ViewStretch)
	end)
end
Camera.CameraSubject = Instance.new("Part")
Try("camera-subject-nil", function()
	Camera.CameraSubject = nil
end)
Camera.CFrame = CFrame.new()
local Ahead = Camera:WorldToViewportPoint(Vector3.new(0, 0, -10))
print("viewport-point-depth " .. string.format("%.5f", Ahead.Z))
local Behind = Camera:WorldToViewportPoint(Vector3.new(0, 0, 10))
print("viewport-point-behind-depth " .. string.format("%.5f", Behind.Z))
