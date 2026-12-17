-- What every documented property of a new instance reads, for Studio to record (Roblox's reference states few of these defaults):
-- one line per class and property, its own and those it inherits. A class or property Studio does not have says so.
-- Classes and properties: the reference's, creator-docs 998990ac, without what a game script may not read.
local Properties = {
	AdGui = "AdShape EnableVideoAds FallbackImage FallbackImageContent Status",
	BillboardGui = "Active Adornee AlwaysOnTop Brightness ClipsDescendants CurrentDistance DistanceLowerLimit DistanceStep"
		.. " DistanceUpperLimit ExtentsOffset ExtentsOffsetWorldSpace LightInfluence MaxDistance PlayerToHideFrom Size SizeOffset"
		.. " StudsOffset StudsOffsetWorldSpace",
	CanvasGroup = "GroupColor3 GroupTransparency",
	Frame = "Style",
	GuiBase2d = "AbsolutePosition AbsoluteRotation AbsoluteSize AutoLocalize RootLocalizationTable SelectionBehaviorDown"
		.. " SelectionBehaviorLeft SelectionBehaviorRight SelectionBehaviorUp SelectionGroup",
	GuiButton = "AutoButtonColor HoverHapticEffect Modal PressHapticEffect Selected Style",
	GuiObject = "Active AnchorPoint AutomaticSize BackgroundColor3 BackgroundTransparency BorderColor3 BorderMode BorderSizePixel"
		.. " ClipsDescendants Draggable GuiState InputSink Interactable LayoutOrder NextSelectionDown NextSelectionLeft"
		.. " NextSelectionRight NextSelectionUp Position Rotation Selectable SelectionImageObject SelectionOrder Size"
		.. " SizeConstraint Visible ZIndex",
	ImageButton = "HoverImage HoverImageContent Image ImageColor3 ImageContent ImageRectOffset ImageRectSize ImageTransparency IsLoaded"
		.. " PressedImage PressedImageContent ResampleMode ScaleType SliceCenter SliceScale TileSize",
	ImageLabel = "Image ImageColor3 ImageContent ImageRectOffset ImageRectSize ImageTransparency IsLoaded ResampleMode ScaleType"
		.. " SliceCenter SliceScale TileSize",
	InputActionLabel = "FontFace ImageColor3 ImageTransparency InputAction ResolvedImageContent ResolvedText TextColor3 TextSize"
		.. " TextTransparency TextWrapped TextXAlignment TextYAlignment",
	LayerCollector = "Enabled ResetOnSpawn ZIndexBehavior",
	ScreenGui = "ClipToDeviceSafeArea DisplayOrder IgnoreGuiInset SafeAreaCompatibility ScreenInsets",
	ScrollingFrame = "AbsoluteCanvasSize AbsoluteWindowSize AutomaticCanvasSize BottomImage BottomImageContent CanvasPosition CanvasSize"
		.. " ElasticBehavior HorizontalScrollBarInset MidImage MidImageContent ScrollBarImageColor3 ScrollBarImageTransparency"
		.. " ScrollBarThickness ScrollingDirection ScrollingEnabled TopImage TopImageContent VerticalScrollBarInset"
		.. " VerticalScrollBarPosition",
	SurfaceGui = "AlwaysOnTop Brightness CanvasSize ClipsDescendants LightInfluence MaxDistance PixelsPerStud SizingMode"
		.. " ToolPunchThroughDistance ZOffset",
	SurfaceGuiBase = "Active Adornee Face",
	TextBox = "ClearTextOnFocus ContentText CursorPosition FontFace FontSize LineHeight MaxVisibleGraphemes MultiLine"
		.. " OpenTypeFeatures OpenTypeFeaturesError PlaceholderColor3 PlaceholderText RichText SelectionStart ShowNativeInput"
		.. " Text TextBounds TextColor3 TextDirection TextEditable TextFits TextScaled TextSize TextStrokeColor3"
		.. " TextStrokeTransparency TextTransparency TextTruncate TextWrap TextWrapped TextXAlignment TextYAlignment",
	TextButton = "ContentText FontFace FontSize LineHeight MaxVisibleGraphemes OpenTypeFeatures OpenTypeFeaturesError RichText Text"
		.. " TextBounds TextColor3 TextDirection TextFits TextScaled TextSize TextStrokeColor3 TextStrokeTransparency"
		.. " TextTransparency TextTruncate TextWrap TextWrapped TextXAlignment TextYAlignment",
	TextChannelWindow = "FontFace Target UseDefaultFont",
	TextLabel = "ContentText FontFace FontSize LineHeight MaxVisibleGraphemes OpenTypeFeatures OpenTypeFeaturesError RichText Text"
		.. " TextBounds TextColor3 TextDirection TextFits TextScaled TextSize TextStrokeColor3 TextStrokeTransparency"
		.. " TextTransparency TextTruncate TextWrap TextWrapped TextXAlignment TextYAlignment",
	VideoDisplay = "ResampleMode ScaleType TileSize VideoColor3 VideoRectOffset VideoRectSize VideoTransparency",
}
-- { class, the classes its properties are from }
local Classes = {
	{ "AdGui", "AdGui SurfaceGuiBase LayerCollector GuiBase2d" },
	{ "BillboardGui", "BillboardGui LayerCollector GuiBase2d" },
	{ "CanvasGroup", "CanvasGroup GuiObject GuiBase2d" },
	{ "Frame", "Frame GuiObject GuiBase2d" },
	{ "GuiMain", "ScreenGui LayerCollector GuiBase2d" },
	{ "ImageButton", "ImageButton GuiButton GuiObject GuiBase2d" },
	{ "ImageLabel", "ImageLabel GuiObject GuiBase2d" },
	{ "InputActionLabel", "InputActionLabel GuiObject GuiBase2d" },
	{ "ScreenGui", "ScreenGui LayerCollector GuiBase2d" },
	{ "ScrollingFrame", "ScrollingFrame GuiObject GuiBase2d" },
	{ "SurfaceGui", "SurfaceGui SurfaceGuiBase LayerCollector GuiBase2d" },
	{ "TextBox", "TextBox GuiObject GuiBase2d" },
	{ "TextButton", "TextButton GuiButton GuiObject GuiBase2d" },
	{ "TextChannelWindow", "TextChannelWindow GuiObject GuiBase2d" },
	{ "TextLabel", "TextLabel GuiObject GuiBase2d" },
	{ "VideoDisplay", "VideoDisplay GuiObject GuiBase2d" },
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
