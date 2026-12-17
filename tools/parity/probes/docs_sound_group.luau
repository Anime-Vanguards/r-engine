-- SoundGroup as Roblox's reference states it (expected/docs_sound_group.txt names the page): Volume, the multiplier on
-- its sounds, "can range from 0 to 10": values inside the range (ends included) read back as written
-- not counted (only type, existence, no-error or a read-back): SoundGroup.Volume
local function F(X)
	return string.format("%.5f", X)
end
local Group = Instance.new("SoundGroup")
print("classname " .. Group.ClassName)
for _, Case in { 0.5, 2.5, 0, 10 } do
	Group.Volume = Case
	print("volume " .. P.num(Case) .. " " .. F(Group.Volume))
end
-- "If the SoundGroup has any SoundEffects as children, those effects will be applied to all of the Sounds in the group"
local Effect = Instance.new("EchoSoundEffect")
Effect.Parent = Group
print("effect-child " .. tostring(Group:FindFirstChildWhichIsA("SoundEffect") == Effect))
