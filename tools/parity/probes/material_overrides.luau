-- MaterialService's overrides and MaterialVariants as a script changes them: an override that names no variant, or one of another
-- material, reads back as it was set; an override cleared with the material's own name or with ""; a variant renamed, taken out and
-- put back while an override names it; which of two variants of one name and material counts; and what Changed says of it all.
-- (a game script may not write BaseMaterial, so every variant here is a Plastic one, a new MaterialVariant's)
-- members: MaterialService:GetBaseMaterialOverride, MaterialService:SetBaseMaterialOverride, MaterialService:GetMaterialVariant
local Service = game:GetService("MaterialService")
local Plastic = Enum.Material.Plastic
local Before = Service:GetBaseMaterialOverride(Plastic)
local function Override(Material)
	return `[{Service:GetBaseMaterialOverride(Material or Plastic)}]`
end
local First = Instance.new("MaterialVariant")
local Second = Instance.new("MaterialVariant")
local function Found(Name)
	local Variant = Service:GetMaterialVariant(Plastic, Name)
	return if Variant == nil then "nil" elseif Variant == First then "first" elseif Variant == Second then "second" else "other"
end
local Heard = {}
local Connection = Service.Changed:Connect(function(Property)
	table.insert(Heard, tostring(Property))
end)
local function Settle()
	for _ = 1, 3 do
		task.wait()
	end
end

print("at first", Override(), Override(Enum.Material.Wood))
print("the property itself", P.try(function()
	return (Service :: any).PlasticName
end))
print("its signal", P.try(function()
	return typeof(Service:GetPropertyChangedSignal("PlasticName"))
end))
Service:SetBaseMaterialOverride(Plastic, "Nowhere")
print("a variant that is not there", Override(), Found("Nowhere"))
First.Name = "Probe"
First.Parent = Service
Service:SetBaseMaterialOverride(Enum.Material.Wood, "Probe")
print("a variant of another material", Override(Enum.Material.Wood), tostring(Service:GetMaterialVariant(Enum.Material.Wood, "Probe")))
Service:SetBaseMaterialOverride(Enum.Material.Wood, "Wood")
print("its own name", Override(Enum.Material.Wood))
Service:SetBaseMaterialOverride(Plastic, "")
print("no name", Override())
Service:SetBaseMaterialOverride(Plastic, "Probe")
print("set", Override(), Found("Probe"))
First.Name = "Renamed"
print("renamed", Override(), Found("Probe"), Found("Renamed"))
Settle()
print("renamed, later", Override(), Found("Probe"), Found("Renamed"))
First.Name = "Probe"
print("named back", Override(), Found("Probe"), Found("Renamed"))
First.Parent = nil
print("taken out", Override(), Found("Probe"))
Settle()
print("taken out, later", Override(), Found("Probe"))
First.Parent = Service
print("put back", Override(), Found("Probe"))
Second.Name = "Probe"
Second.Parent = Service
print("two of the name", Found("Probe"))
First.Name = "Other"
print("the first renamed", Found("Probe"), Found("Other"))
First.Name = "Probe"
print("the first named back", Found("Probe"))
Second.Parent = nil
Second.Parent = Service
print("the second put in again", Found("Probe"))
First.Parent = nil
First.Parent = Service
print("the first put in again", Found("Probe"))
Second:Destroy()
print("the second destroyed", Found("Probe"))
First:Destroy()
print("both destroyed", Override(), Found("Probe"))
Service:SetBaseMaterialOverride(Plastic, Before)
print("as at first", Override())
Settle()
Connection:Disconnect()
print("Changed", #Heard, table.concat(Heard, " "))
