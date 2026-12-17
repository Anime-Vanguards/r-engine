-- What every documented property of a new instance reads, for Studio to record (Roblox's reference states few of these defaults):
-- one line per class and property, its own and those it inherits. A class or property Studio does not have says so.
-- Classes and properties: the reference's, creator-docs 998990ac, without what a game script may not read.
local Properties = {
	ArcHandles = "Axes",
	BoxHandleAdornment = "DoubleSided Shading Size",
	ConeHandleAdornment = "DoubleSided Height Hollow Radius Shading",
	CylinderHandleAdornment = "Angle DoubleSided Height InnerRadius Radius Shading",
	FloorWire = "CycleOffset From StudsBetweenTextures Texture TextureSize To Velocity WireRadius",
	GuiBase3d = "Color3 Transparency Visible",
	HandleAdornment = "AdornCullingMode AlwaysOnTop CFrame SizeRelativeOffset ZIndex",
	Handles = "Faces Style",
	ImageHandleAdornment = "DoubleSided Image ImageContent Size",
	InstanceAdornment = "Adornee",
	LineHandleAdornment = "Length Thickness",
	PVAdornment = "Adornee",
	PartAdornment = "Adornee",
	PyramidHandleAdornment = "DoubleSided Height Shading Sides Size",
	SelectionBox = "LineThickness SurfaceColor3 SurfaceTransparency",
	SelectionLasso = "Humanoid",
	SelectionPartLasso = "Part",
	SelectionPointLasso = "Point",
	SelectionSphere = "SurfaceColor3 SurfaceTransparency",
	SphereHandleAdornment = "DoubleSided Radius Shading",
	SurfaceSelection = "TargetSurface",
	WireframeHandleAdornment = "Scale Thickness",
}
-- { class, the classes its properties are from }
local Classes = {
	{ "ArcHandles", "ArcHandles PartAdornment GuiBase3d" },
	{ "BoxHandleAdornment", "BoxHandleAdornment HandleAdornment PVAdornment GuiBase3d" },
	{ "ConeHandleAdornment", "ConeHandleAdornment HandleAdornment PVAdornment GuiBase3d" },
	{ "CylinderHandleAdornment", "CylinderHandleAdornment HandleAdornment PVAdornment GuiBase3d" },
	{ "FloorWire", "FloorWire GuiBase3d" },
	{ "Handles", "Handles PartAdornment GuiBase3d" },
	{ "ImageHandleAdornment", "ImageHandleAdornment HandleAdornment PVAdornment GuiBase3d" },
	{ "LineHandleAdornment", "LineHandleAdornment HandleAdornment PVAdornment GuiBase3d" },
	{ "PyramidHandleAdornment", "PyramidHandleAdornment HandleAdornment PVAdornment GuiBase3d" },
	{ "SelectionBox", "SelectionBox InstanceAdornment GuiBase3d" },
	{ "SelectionPartLasso", "SelectionPartLasso SelectionLasso GuiBase3d" },
	{ "SelectionPointLasso", "SelectionPointLasso SelectionLasso GuiBase3d" },
	{ "SelectionSphere", "SelectionSphere PVAdornment GuiBase3d" },
	{ "SphereHandleAdornment", "SphereHandleAdornment HandleAdornment PVAdornment GuiBase3d" },
	{ "SurfaceSelection", "SurfaceSelection PartAdornment GuiBase3d" },
	{ "WireframeHandleAdornment", "WireframeHandleAdornment HandleAdornment PVAdornment GuiBase3d" },
}
local function Show(Value)
	local Type = typeof(Value)
	if Type == "number" then
		return string.format("%.6g", Value)
	elseif Type == "string" then
		return string.format("%q", Value)
	elseif Type == "Instance" then
		return Value.ClassName
	elseif Type == "Content" then
		return "Content " .. Value.SourceType.Name .. " " .. tostring(Value.Uri)
	elseif Type == "table" then
		return "table of " .. #Value
	end
	return Type .. " " .. tostring(Value)
end
for _, Class in Classes do
	local Made, Object = pcall(Instance.new, Class[1])
	if not Made then
		print(Class[1] .. " not creatable")
		continue
	end
	for Declaring in string.gmatch(Class[2], "%S+") do
		for Property in string.gmatch(Properties[Declaring], "%S+") do
			local Read, Value = pcall(function()
				return (Object :: any)[Property]
			end)
			print(Class[1] .. "." .. Property .. " " .. (if Read then Show(Value) else "not readable"))
		end
	end
	Object:Destroy()
end
