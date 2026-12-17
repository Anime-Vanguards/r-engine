-- What Roblox's reference states of RespectFilteringEnabled's default and DefaultListenerLocation read
-- (expected/docs_sound_service_conflict.txt names the page), kept apart from docs_sound_service.luau: rbx-dom's open-
-- source class default (MIT), which r-engine reads, and an older measurement of the read's capability disagree, so
-- r-engine stays as it is until Studio is recorded.
-- members: SoundService.RespectFilteringEnabled, SoundService.DefaultListenerLocation
local SoundService = game:GetService("SoundService")
-- "Default is true"
print("respectfiltering-default " .. tostring(SoundService.RespectFilteringEnabled))
-- security: read None (a failed read prints "error" so the lines after it still run)
local ReadOk, IsListenerLocation = pcall(function()
	return SoundService.DefaultListenerLocation.EnumType == Enum.ListenerLocation
end)
print("defaultlistener-enum " .. (if ReadOk then tostring(IsListenerLocation) else "error"))
