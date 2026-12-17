-- What every documented property of a new instance reads, for Studio to record (Roblox's reference states few of these defaults):
-- one line per class and property, its own and those it inherits. A class or property Studio does not have says so.
-- Classes and properties: the reference's, creator-docs 998990ac, without what a game script may not read.
local Properties = {
	AudioAnalyzer = "PeakLevel RmsLevel SpectrumEnabled WindowSize",
	AudioChannelMixer = "Layout",
	AudioChannelSplitter = "Layout",
	AudioChorus = "Bypass Depth Mix Rate",
	AudioCompressor = "Attack Bypass MakeupGain Ratio Release Threshold",
	AudioDeviceInput = "AccessType Active Muted Player Volume",
	AudioDeviceOutput = "Player",
	AudioDistortion = "Bypass Level",
	AudioEcho = "Bypass DelayTime DryLevel Feedback RampTime WetLevel",
	AudioEmitter = "AcousticSimulationEnabled AudioInteractionGroup DistanceAttenuationBounds DistanceAttenuationMode PositionInstance"
		.. " PositionType SimulationFidelity",
	AudioEqualizer = "Bypass HighGain LowGain MidGain MidRange",
	AudioFader = "Bypass Volume",
	AudioFilter = "Bypass FilterType Frequency Gain Q",
	AudioFlanger = "Bypass Depth Mix Rate",
	AudioGate = "Attack Bypass Release Threshold",
	AudioLimiter = "Bypass MaxLevel Release",
	AudioListener = "AcousticSimulationEnabled AudioInteractionGroup PositionInstance PositionType SimulationFidelity",
	AudioPitchShifter = "Bypass Pitch WindowSize",
	AudioPlayer = "Asset AudioContent AutoLoad AutoPlay IsPlaying IsReady LoopRegion Looping PlaybackRegion PlaybackSpeed TimeLength"
		.. " TimePosition Volume",
	AudioRecorder = "IsRecording Layout TimeLength",
	AudioReverb = "Bypass DecayRatio DecayTime Density Diffusion DryLevel EarlyDelayTime HighCutFrequency LateDelayTime"
		.. " LowShelfFrequency LowShelfGain ReferenceFrequency WetLevel",
	AudioSearchParams = "Album Artist AudioSubType AudioSubtype MaxDuration MaxPageSize MinDuration SearchKeyword SortType Tag Title",
	AudioSpeechToText = "Enabled Text VoiceDetected",
	AudioStreamReader = "Layout SampleFormat SampleRate WindowSize",
	AudioStreamWriter = "Layout SampleFormat SampleRate WindowSize",
	AudioTextToSpeech = "AutoLocalize IsLoaded IsPlaying Looping Pitch PlaybackSpeed Speed Text TimeLength TimePosition VoiceId Volume",
	AudioTremolo = "Bypass Depth Duty Frequency Shape Skew Square",
	ChorusSoundEffect = "Depth Mix Rate",
	CompressorSoundEffect = "Attack GainMakeup Ratio Release SideChain Threshold",
	DistortionSoundEffect = "Level",
	EchoSoundEffect = "Delay DryLevel Feedback WetLevel",
	EqualizerSoundEffect = "HighGain LowGain MidGain",
	FlangeSoundEffect = "Depth Mix Rate",
	PitchShiftSoundEffect = "Octave",
	ReverbSoundEffect = "DecayTime Density Diffusion DryLevel WetLevel",
	Sound = "AudioContent EmitterSize IsLoaded LoopRegion Looped MaxDistance MinDistance Pitch PlayOnRemove PlaybackLoudness"
		.. " PlaybackRegion PlaybackRegionsEnabled PlaybackSpeed Playing RollOffMaxDistance RollOffMinDistance RollOffMode"
		.. " SoundGroup SoundId TimeLength TimePosition Volume isPlaying",
	SoundEffect = "Enabled Priority",
	SoundGroup = "Volume",
	TremoloSoundEffect = "Depth Duty Frequency",
}
-- { class, the classes its properties are from }
local Classes = {
	{ "AudioAnalyzer", "AudioAnalyzer" },
	{ "AudioChannelMixer", "AudioChannelMixer" },
	{ "AudioChannelSplitter", "AudioChannelSplitter" },
	{ "AudioChorus", "AudioChorus" },
	{ "AudioCompressor", "AudioCompressor" },
	{ "AudioDeviceInput", "AudioDeviceInput" },
	{ "AudioDeviceOutput", "AudioDeviceOutput" },
	{ "AudioDistortion", "AudioDistortion" },
	{ "AudioEcho", "AudioEcho" },
	{ "AudioEmitter", "AudioEmitter" },
	{ "AudioEqualizer", "AudioEqualizer" },
	{ "AudioFader", "AudioFader" },
	{ "AudioFilter", "AudioFilter" },
	{ "AudioFlanger", "AudioFlanger" },
	{ "AudioGate", "AudioGate" },
	{ "AudioLimiter", "AudioLimiter" },
	{ "AudioListener", "AudioListener" },
	{ "AudioPitchShifter", "AudioPitchShifter" },
	{ "AudioPlayer", "AudioPlayer" },
	{ "AudioRecorder", "AudioRecorder" },
	{ "AudioReverb", "AudioReverb" },
	{ "AudioSearchParams", "AudioSearchParams" },
	{ "AudioSpeechToText", "AudioSpeechToText" },
	{ "AudioStreamReader", "AudioStreamReader" },
	{ "AudioStreamWriter", "AudioStreamWriter" },
	{ "AudioTextToSpeech", "AudioTextToSpeech" },
	{ "AudioTremolo", "AudioTremolo" },
	{ "ChorusSoundEffect", "ChorusSoundEffect SoundEffect" },
	{ "CompressorSoundEffect", "CompressorSoundEffect SoundEffect" },
	{ "DistortionSoundEffect", "DistortionSoundEffect SoundEffect" },
	{ "EchoSoundEffect", "EchoSoundEffect SoundEffect" },
	{ "EqualizerSoundEffect", "EqualizerSoundEffect SoundEffect" },
	{ "FlangeSoundEffect", "FlangeSoundEffect SoundEffect" },
	{ "PitchShiftSoundEffect", "PitchShiftSoundEffect SoundEffect" },
	{ "ReverbSoundEffect", "ReverbSoundEffect SoundEffect" },
	{ "Sound", "Sound" },
	{ "SoundGroup", "SoundGroup" },
	{ "TremoloSoundEffect", "TremoloSoundEffect SoundEffect" },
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
