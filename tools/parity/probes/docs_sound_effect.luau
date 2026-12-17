-- SoundEffect as Roblox's reference states it (expected/docs_sound_effect.txt names the page): the base class of the
-- nine sound effects, which cannot be created itself; on every one of them Enabled is true and Priority 0 by default,
-- and both read back as set
-- members: SoundEffect.Enabled, SoundEffect.Priority
local Classes = {
	"ChorusSoundEffect",
	"CompressorSoundEffect",
	"DistortionSoundEffect",
	"EchoSoundEffect",
	"EqualizerSoundEffect",
	"FlangeSoundEffect",
	"PitchShiftSoundEffect",
	"ReverbSoundEffect",
	"TremoloSoundEffect",
}
-- tagged NotCreatable
print("new-soundeffect-ok " .. tostring((pcall(Instance.new, "SoundEffect"))))
for _, Class in Classes do
	local Effect = Instance.new(Class)
	-- "Toggles the effect on and off. True by default." / "when Priority equals 0 (which is the default)"
	print(Class .. " isa " .. tostring(Effect:IsA("SoundEffect")) .. " enabled " .. tostring(Effect.Enabled) .. " priority " .. P.num(Effect.Priority))
end
local Effect = Instance.new("ReverbSoundEffect")
Effect.Enabled = false
print("enabled-set " .. tostring(Effect.Enabled))
Effect.Enabled = true
print("enabled-reset " .. tostring(Effect.Enabled))
-- Priority is an int: higher values apply earlier, any value but 0 replaces the base priority
for _, Case in { 5, -3, 100 } do
	Effect.Priority = Case
	print("priority " .. P.num(Case) .. " " .. P.num(Effect.Priority))
end
-- "can be applied to either a Sound or SoundGroup by being parented to either"; "Multiple effects can be applied"
local Sound = Instance.new("Sound")
local First, Second = Instance.new("ChorusSoundEffect"), Instance.new("EchoSoundEffect")
First.Parent = Sound
Second.Parent = Sound
print("effects-on-sound " .. P.num(#Sound:GetChildren()))
