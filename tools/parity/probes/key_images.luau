-- parity: capture=hand
-- No gamepad connected. Compare every nonempty result and count all keys so empty results are covered too.
-- members: UserInputService.GetImageForKeyCode
local Input = game:GetService("UserInputService")
local Keys = Enum.KeyCode:GetEnumItems()
local Images = {}
for _, Key in Keys do
	local Image = Input:GetImageForKeyCode(Key)
	if Image ~= "" then
		table.insert(Images, Key.Name .. "=" .. Image)
	end
end
table.sort(Images)
print(Input.GamepadEnabled, #Keys, #Images)
for _, Image in Images do
	print(Image)
end
