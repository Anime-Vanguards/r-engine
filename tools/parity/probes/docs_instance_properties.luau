-- Instance's property-state methods as Roblox's reference states them (expected/docs_instance_properties.txt names the
-- page): IsPropertyModified is false on an instance from Instance.new and true while a value differs from the
-- code-instantiated default; ResetPropertyToDefault (the page's TextLabel Rotation example: default 0); GetStyled returns the
-- explicitly modified value or else the default; GetStyledPropertyChangedSignal returns the same event per property name
-- members: Instance:IsPropertyModified, Instance:ResetPropertyToDefault, Instance:GetStyled, Instance:GetStyledPropertyChangedSignal
local Label = Instance.new("TextLabel")
local Folder = Instance.new("Folder")

-- "If called on an instance newly created via code (Instance.new()), this method will return false"
print("modified-new-backgroundcolor3 " .. tostring(Label:IsPropertyModified("BackgroundColor3")))
print("modified-new-rotation " .. tostring(Label:IsPropertyModified("Rotation")))
print("modified-new-name " .. tostring(Folder:IsPropertyModified("Name")))
-- "Returns true if the value stored in the specified property is not equal to the code-instantiated default"
Label.Rotation = 45
print("modified-set " .. tostring(Label:IsPropertyModified("Rotation")))
print("modified-other " .. tostring(Label:IsPropertyModified("BackgroundColor3")))
Folder.Name = "Changed"
print("modified-name " .. tostring(Folder:IsPropertyModified("Name")))

-- GetStyled: "the styled or explicitly modified value of the specified property, or else the default property value"
print("styled-modified " .. P.num(Label:GetStyled("Rotation")))
local Plain = Instance.new("TextLabel")
print("styled-default " .. P.num(Plain:GetStyled("Rotation")))

-- "calling ResetPropertyToDefault("Rotation") on a TextLabel is equivalent to setting its Rotation to 0"
Label:ResetPropertyToDefault("Rotation")
print("reset-value " .. P.num(Label.Rotation))
print("reset-modified " .. tostring(Label:IsPropertyModified("Rotation")))
print("reset-styled " .. P.num(Label:GetStyled("Rotation")))

-- "Subsequent calls to this method on the same object with the same property name return the same event"
print("styled-signal-same " .. tostring(Label:GetStyledPropertyChangedSignal("Rotation") == Label:GetStyledPropertyChangedSignal("Rotation")))
print("styled-signal-type " .. typeof(Label:GetStyledPropertyChangedSignal("Rotation")))
