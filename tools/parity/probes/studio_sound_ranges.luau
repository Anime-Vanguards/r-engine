-- What a write outside a stated range does, for the sound and audio properties whose pages give only "Range: a to b"
-- or "Ranges from a to b" (no word on clamping): each property written one value above and one below its range on a new
-- instance, and read back; also AudioEqualizer.MidRange written outside its 200 to 20,000 Hz crossover range
-- members: ChorusSoundEffect.Depth, ChorusSoundEffect.Mix, ChorusSoundEffect.Rate, CompressorSoundEffect.Attack
-- members: CompressorSoundEffect.GainMakeup, CompressorSoundEffect.Release, CompressorSoundEffect.Threshold
-- members: DistortionSoundEffect.Level, EchoSoundEffect.Delay, EchoSoundEffect.DryLevel, EchoSoundEffect.Feedback
-- members: EchoSoundEffect.WetLevel, EqualizerSoundEffect.HighGain, EqualizerSoundEffect.LowGain
-- members: EqualizerSoundEffect.MidGain, FlangeSoundEffect.Depth, FlangeSoundEffect.Mix, FlangeSoundEffect.Rate
-- members: PitchShiftSoundEffect.Octave, ReverbSoundEffect.DecayTime, ReverbSoundEffect.Density
-- members: ReverbSoundEffect.Diffusion, ReverbSoundEffect.DryLevel, ReverbSoundEffect.WetLevel, TremoloSoundEffect.Depth
-- members: TremoloSoundEffect.Duty, TremoloSoundEffect.Frequency, AudioReverb.DecayRatio, AudioReverb.DecayTime
-- members: AudioReverb.Density, AudioReverb.Diffusion, AudioReverb.DryLevel, AudioReverb.EarlyDelayTime
-- members: AudioReverb.HighCutFrequency, AudioReverb.LateDelayTime, AudioReverb.LowShelfFrequency
-- members: AudioReverb.LowShelfGain, AudioReverb.ReferenceFrequency, AudioReverb.WetLevel, SoundGroup.Volume
-- members: AudioPlayer.Volume, AudioPlayer.PlaybackSpeed, AudioFader.Volume, AudioEqualizer.HighGain
-- members: AudioEqualizer.LowGain, AudioEqualizer.MidGain, AudioEqualizer.MidRange
local function F(X)
	return string.format("%.5f", X)
end
-- { class, property, a value above its stated range, a value below it }
local Cases = {
	{ "ChorusSoundEffect", "Depth", 2, -1 }, -- 0 to 1
	{ "ChorusSoundEffect", "Mix", 2, -1 }, -- 0 to 1
	{ "ChorusSoundEffect", "Rate", 40, -1 }, -- 0 to 20
	{ "CompressorSoundEffect", "Attack", 2, -1 }, -- 0.1 to 1
	{ "CompressorSoundEffect", "GainMakeup", 60, -40 }, -- -30 to 30
	{ "CompressorSoundEffect", "Release", 6, -1 }, -- 0 to 5
	{ "CompressorSoundEffect", "Threshold", 1, -90 }, -- -80 to 0
	{ "DistortionSoundEffect", "Level", 2, -1 }, -- 0 to 1
	{ "EchoSoundEffect", "Delay", 6, -1 }, -- 0.01 to 5
	{ "EchoSoundEffect", "DryLevel", 20, -90 }, -- -80 to 10
	{ "EchoSoundEffect", "Feedback", 2, -1 }, -- 0 to 1
	{ "EchoSoundEffect", "WetLevel", 20, -90 }, -- -80 to 10
	{ "EqualizerSoundEffect", "HighGain", 20, -90 }, -- -80 to 10
	{ "EqualizerSoundEffect", "LowGain", 20, -90 }, -- -80 to 10
	{ "EqualizerSoundEffect", "MidGain", 20, -90 }, -- -80 to 10
	{ "FlangeSoundEffect", "Depth", 2, -1 }, -- 0.01 to 1
	{ "FlangeSoundEffect", "Mix", 2, -1 }, -- 0 to 1
	{ "FlangeSoundEffect", "Rate", 40, -1 }, -- 0 to 20
	{ "PitchShiftSoundEffect", "Octave", 3, -1 }, -- 0.5 to 2
	{ "ReverbSoundEffect", "DecayTime", 40, -1 }, -- 0.1 to 20
	{ "ReverbSoundEffect", "Density", 2, -1 }, -- 0 to 1
	{ "ReverbSoundEffect", "Diffusion", 2, -1 }, -- 0 to 1
	{ "ReverbSoundEffect", "DryLevel", 20, -90 }, -- -80 to 10
	{ "ReverbSoundEffect", "WetLevel", 20, -90 }, -- -80 to 10
	{ "TremoloSoundEffect", "Depth", 2, -1 }, -- 0 to 1
	{ "TremoloSoundEffect", "Duty", 2, -1 }, -- 0 to 1
	{ "TremoloSoundEffect", "Frequency", 40, -1 }, -- 0.1 to 20
	{ "AudioReverb", "DecayRatio", 2, -1 }, -- 0.1 to 1
	{ "AudioReverb", "DecayTime", 40, -1 }, -- 0.1 to 20
	{ "AudioReverb", "Density", 2, -1 }, -- 0.1 to 1
	{ "AudioReverb", "Diffusion", 2, -1 }, -- 0.1 to 1
	{ "AudioReverb", "DryLevel", 40, -90 }, -- -80 to 20
	{ "AudioReverb", "EarlyDelayTime", 1, -1 }, -- 0 to 0.3
	{ "AudioReverb", "HighCutFrequency", 30000, 10 }, -- 20 to 20,000
	{ "AudioReverb", "LateDelayTime", 1, -1 }, -- 0 to 0.1
	{ "AudioReverb", "LowShelfFrequency", 30000, 10 }, -- 20 to 20,000
	{ "AudioReverb", "LowShelfGain", 20, -40 }, -- -36 to 12
	{ "AudioReverb", "ReferenceFrequency", 30000, 10 }, -- 20 to 20,000
	{ "AudioReverb", "WetLevel", 40, -90 }, -- -80 to 20
	{ "SoundGroup", "Volume", 20, -1 }, -- "can range from 0 to 10"
	{ "AudioPlayer", "Volume", 20, -1 }, -- 0 to 10
	{ "AudioPlayer", "PlaybackSpeed", 40, -1 }, -- 0 to 20
	{ "AudioFader", "Volume", 20, -1 }, -- 0 to 10
	{ "AudioEqualizer", "HighGain", 20, -90 }, -- -80 to 10
	{ "AudioEqualizer", "LowGain", 20, -90 }, -- -80 to 10
	{ "AudioEqualizer", "MidGain", 20, -90 }, -- -80 to 10
}
for _, Case in Cases do
	local Object = Instance.new(Case[1]) :: any
	for Index = 3, 4 do
		local Ok, Result = pcall(function()
			Object[Case[2]] = Case[Index]
			return Object[Case[2]]
		end)
		print(Case[1] .. "." .. Case[2] .. " " .. P.num(Case[Index]) .. " " .. (if Ok then F(Result) else "error " .. P.err(Result)))
	end
end
local Equalizer = Instance.new("AudioEqualizer")
for _, Range in { NumberRange.new(100, 30000), NumberRange.new(100, 4000), NumberRange.new(400, 30000) } do
	local Ok, Result = pcall(function()
		Equalizer.MidRange = Range
		return Equalizer.MidRange
	end)
	print("AudioEqualizer.MidRange " .. P.nums(Range.Min, Range.Max) .. " " .. (if Ok then F(Result.Min) .. " " .. F(Result.Max) else "error " .. P.err(Result)))
end
