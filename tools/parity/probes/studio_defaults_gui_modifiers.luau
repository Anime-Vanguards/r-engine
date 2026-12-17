-- What every documented property of a new instance reads, for Studio to record (Roblox's reference states few of these defaults):
-- one line per class and property, its own and those it inherits. A class or property Studio does not have says so.
-- Classes and properties: the reference's, creator-docs 998990ac, without what a game script may not read.
local Properties = {
	UIAspectRatioConstraint = "AspectRatio AspectType DominantAxis",
	UIBlur = "Color Enabled Strength Transparency",
	UICorner = "BottomLeftRadius BottomRightRadius CornerRadius TopLeftRadius TopRightRadius",
	UIDragDetector = "ActivatedCursorIcon ActivatedCursorIconContent BoundingBehavior BoundingUI CursorIcon CursorIconContent DragAxis"
		.. " DragRelativity DragRotation DragSpace DragStyle DragUDim2 Enabled MaxDragAngle MaxDragTranslation MinDragAngle"
		.. " MinDragTranslation ReferenceUIInstance ResponseStyle SelectionModeDragSpeed SelectionModeRotateSpeed"
		.. " UIDragSpeedAxisMapping",
	UIFlexItem = "FlexMode GrowRatio ItemLineAlignment ShrinkRatio",
	UIGradient = "Color Enabled Offset Rotation Scale TileMode Transparency Type",
	UIGridLayout = "AbsoluteCellCount AbsoluteCellSize CellPadding CellSize FillDirectionMaxCells StartCorner",
	UIGridStyleLayout = "AbsoluteContentSize FillDirection HorizontalAlignment SortOrder VerticalAlignment",
	UIListLayout = "HorizontalFlex ItemLineAlignment Padding VerticalFlex Wraps",
	UIPadding = "PaddingBottom PaddingLeft PaddingRight PaddingTop",
	UIPageLayout = "Animated Circular CurrentPage EasingDirection EasingStyle GamepadInputEnabled Padding ScrollWheelInputEnabled"
		.. " TouchInputEnabled TweenTime",
	UIScale = "Scale",
	UIShadow = "BlurRadius Color Enabled Inset Mode Offset ShowBehindParent Spread Transparency ZIndex",
	UISizeConstraint = "MaxSize MinSize",
	UIStroke = "ApplyStrokeMode BorderOffset BorderStrokePosition Color Enabled LineJoinMode StrokeSizingMode Thickness Transparency"
		.. " ZIndex",
	UITableLayout = "FillEmptySpaceColumns FillEmptySpaceRows MajorAxis Padding",
	UITextSizeConstraint = "MaxTextSize MinTextSize",
}
-- { class, the classes its properties are from }
local Classes = {
	{ "UIAspectRatioConstraint", "UIAspectRatioConstraint" },
	{ "UIBlur", "UIBlur" },
	{ "UICorner", "UICorner" },
	{ "UIDragDetector", "UIDragDetector" },
	{ "UIFlexItem", "UIFlexItem" },
	{ "UIGradient", "UIGradient" },
	{ "UIGridLayout", "UIGridLayout UIGridStyleLayout" },
	{ "UIListLayout", "UIListLayout UIGridStyleLayout" },
	{ "UIPadding", "UIPadding" },
	{ "UIPageLayout", "UIPageLayout UIGridStyleLayout" },
	{ "UIScale", "UIScale" },
	{ "UIShadow", "UIShadow" },
	{ "UISizeConstraint", "UISizeConstraint" },
	{ "UIStroke", "UIStroke" },
	{ "UITableLayout", "UITableLayout UIGridStyleLayout" },
	{ "UITextSizeConstraint", "UITextSizeConstraint" },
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
