-- Defaults the reference does not state for the legacy sound classes and the audio API, as a new instance (and the
-- place's SoundService) holds them: Sound's playback and roll-off properties, SoundService's reverb, roll-off scale,
-- acoustic simulation and default listener, AudioPlayer's flags, volume, speed and regions, the effect levels of
-- AudioFader, AudioEqualizer and AudioReverb, AudioAnalyzer's spectrum settings, AudioEmitter/AudioListener's
-- interaction group and acoustic flag, CompressorSoundEffect's Ratio and SideChain, and Wire's TargetName
-- members: Sound.Looped, Sound.PlaybackSpeed, Sound.RollOffMinDistance, Sound.RollOffMaxDistance, Sound.RollOffMode
-- members: Sound.SoundId, Sound.PlaybackRegion, Sound.LoopRegion, Sound.PlaybackRegionsEnabled, Sound.PlayOnRemove
-- members: Sound.Playing, Sound.TimePosition, Sound.SoundGroup, SoundGroup.Volume
-- members: SoundService.AmbientReverb, SoundService.RolloffScale, SoundService.AcousticSimulationEnabled
-- members: SoundService.DefaultListenerLocation, SoundService.ListenerObject
-- members: AudioPlayer.AutoLoad, AudioPlayer.AutoPlay, AudioPlayer.Looping, AudioPlayer.Volume, AudioPlayer.PlaybackSpeed
-- members: AudioPlayer.TimeLength, AudioPlayer.TimePosition, AudioPlayer.PlaybackRegion, AudioPlayer.LoopRegion
-- members: AudioFader.Volume, AudioFader.Bypass, AudioEqualizer.HighGain, AudioEqualizer.LowGain, AudioEqualizer.MidGain
-- members: AudioEqualizer.MidRange, AudioReverb.DecayRatio, AudioReverb.DecayTime, AudioReverb.Density
-- members: AudioReverb.Diffusion, AudioReverb.DryLevel, AudioReverb.EarlyDelayTime, AudioReverb.HighCutFrequency
-- members: AudioReverb.LateDelayTime, AudioReverb.LowShelfFrequency, AudioReverb.LowShelfGain
-- members: AudioReverb.ReferenceFrequency, AudioReverb.WetLevel, AudioAnalyzer.SpectrumEnabled, AudioAnalyzer.WindowSize
-- members: AudioEmitter.AudioInteractionGroup, AudioEmitter.AcousticSimulationEnabled, AudioListener.AudioInteractionGroup
-- members: AudioListener.AcousticSimulationEnabled, CompressorSoundEffect.Ratio, CompressorSoundEffect.SideChain
-- members: Wire.TargetName
local function Show(Value)
	local Kind = typeof(Value)
	if Kind == "number" then
		return P.f32(Value)
	elseif Kind == "NumberRange" then
		return P.f32(Value.Min) .. " " .. P.f32(Value.Max)
	elseif Kind == "EnumItem" then
		return Value.Name
	elseif Kind == "Instance" then
		return Value.ClassName
	end
	return tostring(Value)
end
local function Read(Object, Names)
	for _, Name in Names do
		local Ok, Value = pcall(function()
			return (Object :: any)[Name]
		end)
		print(Object.ClassName .. "." .. Name .. " " .. (if Ok then Show(Value) else "error " .. P.err(Value)))
	end
end
Read(Instance.new("Sound"), {
	"Looped",
	"PlaybackSpeed",
	"RollOffMinDistance",
	"RollOffMaxDistance",
	"RollOffMode",
	"SoundId",
	"PlaybackRegion",
	"LoopRegion",
	"PlaybackRegionsEnabled",
	"PlayOnRemove",
	"Playing",
	"TimePosition",
	"SoundGroup",
})
Read(Instance.new("SoundGroup"), { "Volume" })
Read(game:GetService("SoundService"), {
	"AmbientReverb",
	"RolloffScale",
	"AcousticSimulationEnabled",
	"DefaultListenerLocation",
	"ListenerObject",
})
Read(Instance.new("AudioPlayer"), {
	"AutoLoad",
	"AutoPlay",
	"Looping",
	"Volume",
	"PlaybackSpeed",
	"TimeLength",
	"TimePosition",
	"PlaybackRegion",
	"LoopRegion",
})
Read(Instance.new("AudioFader"), { "Volume", "Bypass" })
Read(Instance.new("AudioEqualizer"), { "HighGain", "LowGain", "MidGain", "MidRange" })
Read(Instance.new("AudioReverb"), {
	"DecayRatio",
	"DecayTime",
	"Density",
	"Diffusion",
	"DryLevel",
	"EarlyDelayTime",
	"HighCutFrequency",
	"LateDelayTime",
	"LowShelfFrequency",
	"LowShelfGain",
	"ReferenceFrequency",
	"WetLevel",
})
Read(Instance.new("AudioAnalyzer"), { "SpectrumEnabled", "WindowSize" })
Read(Instance.new("AudioEmitter"), { "AudioInteractionGroup", "AcousticSimulationEnabled" })
Read(Instance.new("AudioListener"), { "AudioInteractionGroup", "AcousticSimulationEnabled" })
Read(Instance.new("CompressorSoundEffect"), { "Ratio", "SideChain" })
Read(Instance.new("Wire"), { "TargetName" })
