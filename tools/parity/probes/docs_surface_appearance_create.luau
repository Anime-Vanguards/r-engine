-- AssetService:CreateSurfaceAppearanceAsync as Roblox's reference states it (expected/docs_surface_appearance_create.txt names the
-- pages): "a new SurfaceAppearance object using the provided content maps. Default values are used for all other SurfaceAppearance
-- properties"
-- members: AssetService:CreateSurfaceAppearanceAsync
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local AssetService = game:GetService("AssetService")
local Image = AssetService:CreateEditableImage({ Size = Vector2.new(4, 4) })
Show("create", function()
	local Made = AssetService:CreateSurfaceAppearanceAsync({ ColorMap = Content.fromObject(Image) })
	local Plain = Instance.new("SurfaceAppearance")
	return `{Made.ClassName} its color map the image {Made.ColorMapContent.Object == Image}, no roughness map {Made.RoughnessMapContent.SourceType.Name}, the rest as by default {Made.AlphaMode == Plain.AlphaMode and Made.Color == Plain.Color}`
end)
Show("new-each-time", function()
	local Maps = { ColorMap = Content.fromObject(Image) }
	return AssetService:CreateSurfaceAppearanceAsync(Maps) ~= AssetService:CreateSurfaceAppearanceAsync(Maps)
end)
