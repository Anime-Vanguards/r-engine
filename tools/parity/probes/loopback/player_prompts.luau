-- parity: loopback clients=2
-- Player members a server and two clients record (expected/loopback/player_prompts.txt names the recording): FrustumStreaming's
-- default and a write on each side, HasVerifiedBadge for a play test's player and a server's write, ClearCachedAvatarAppearance
-- on each side and a load after it, PromptAgeCheck on the server ("can target any Player"), on a client's own player and on
-- another player ("When called from a LocalScript, it must target the Players.LocalPlayer"). (Chatted: player_chatted.) No value from a player's account is printed: the badge only as a write's outcome.
-- members: Player.FrustumStreaming, Player.HasVerifiedBadge, Player:ClearCachedAvatarAppearance, Player:PromptAgeCheck
--- server
local Players = P.players()
local One, Two = Players[1], Players[2]
print("frustum default " .. P.try(function()
	return One.FrustumStreaming
end))
print("frustum write " .. P.try(function()
	One.FrustumStreaming = Enum.FrustumStreamingMode.Enabled
	return One.FrustumStreaming
end))
print("badge type " .. typeof(One.HasVerifiedBadge))
print("badge write " .. P.try(function()
	Two.HasVerifiedBadge = not Two.HasVerifiedBadge
	return "done"
end))
print("clear cached " .. P.try(function()
	return One:ClearCachedAvatarAppearance()
end))
print("clear cached load " .. P.try(function()
	local Before = One.Character
	One:LoadCharacterAsync()
	return One.Character ~= nil and One.Character ~= Before
end))
print("age check " .. P.try(function()
	return One:PromptAgeCheck()
end))
print("age check again " .. P.try(function()
	return One:PromptAgeCheck()
end))
P.meet("written")
P.meet("asked")
P.meet("done")
--- client
local Players = P.players()
local Own = game:GetService("Players").LocalPlayer
local Other = if P.client == 1 then Players[2] else Players[1]
P.meet("written")
if P.client == 1 then
	print("frustum read " .. P.try(function()
		return Own.FrustumStreaming
	end))
	print("frustum client write " .. P.try(function()
		Own.FrustumStreaming = Enum.FrustumStreamingMode.Disabled
		return Own.FrustumStreaming
	end))
	print("badge client write " .. P.try(function()
		Own.HasVerifiedBadge = not Own.HasVerifiedBadge
		return "done"
	end))
	print("clear cached " .. P.try(function()
		return Own:ClearCachedAvatarAppearance()
	end))
	print("age check own " .. P.try(function()
		return Own:PromptAgeCheck()
	end))
	print("age check other " .. P.try(function()
		return Other:PromptAgeCheck()
	end))
end
P.meet("asked")
P.meet("done")
