-- HumanoidDescription's rigid accessory properties, "a comma-separated list of asset IDs", as Roblox's reference states them with
-- GetAccessories and SetAccessories (expected/docs_humanoid_description_accessories.txt names the page): with
-- includeRigidAccessories the entries "from the rigid accessory properties" are returned too, and an entry without an Order is
-- "put in the appropriate property according to the AccessoryType"
-- members: HumanoidDescription.HatAccessory, HumanoidDescription.HairAccessory, HumanoidDescription.FaceAccessory
-- members: HumanoidDescription.NeckAccessory, HumanoidDescription.ShouldersAccessory, HumanoidDescription.FrontAccessory
-- members: HumanoidDescription.BackAccessory, HumanoidDescription.WaistAccessory
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Kinds = { { "Hat", "Hat" }, { "Hair", "Hair" }, { "Face", "Face" }, { "Neck", "Neck" }, { "Shoulder", "Shoulders" }, { "Front", "Front" }, { "Back", "Back" }, { "Waist", "Waist" } }
for Index, Kind in Kinds do
	local Type, Property = Enum.AccessoryType[Kind[1]], Kind[2] .. "Accessory"
	-- the property's two ids as GetAccessories gives them, with and without the rigid ones
	Show(Property .. "-get", function()
		local Description = Instance.new("HumanoidDescription")
		Description[Property] = `{Index * 10},{Index * 10 + 1}`
		local Ids = {}
		for _, Entry in Description:GetAccessories(true) do
			if Entry.AccessoryType == Type then
				table.insert(Ids, Entry.AssetId)
			end
		end
		table.sort(Ids)
		return `{table.concat(Ids, " ")} without rigid {#Description:GetAccessories(false)}`
	end)
	Show(Property .. "-set", function()
		local Description = Instance.new("HumanoidDescription")
		Description:SetAccessories({ { AccessoryType = Type, AssetId = Index * 100, IsLayered = false } }, true)
		return Description[Property]
	end)
end
