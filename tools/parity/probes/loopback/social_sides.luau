-- parity: loopback
-- SocialService members as a server and its client record them in a play test (expected/loopback/social_sides.txt names the
-- recording): PromptLinkSharingAsync on a client ("This call is restricted to server scripts") and with arguments that are
-- not a player, ShareSheetClosed connected on the server and not firing on its own, GetPartyAsync for ids that are no party's
-- (not ids at all: one that is would ask Roblox's web), ShowSelfView and HideSelfView on each side and with a position that is not a SelfViewPosition, and
-- PromptFeedbackSubmissionAsync on each side ("This service does not work during playtesting in Roblox Studio") and with
-- options of the wrong type. Calls that would need Roblox's web to answer are not made.
-- members: SocialService:PromptLinkSharingAsync, SocialService.ShareSheetClosed, SocialService:GetPartyAsync
-- members: SocialService:ShowSelfView, SocialService:HideSelfView, SocialService:PromptFeedbackSubmissionAsync
local SocialService = game:GetService("SocialService")
-- a yielding call's outcome within about 2 s, or "waiting"
local function Within(Function, ...)
	local Line = "waiting"
	local Arguments = table.pack(...)
	task.spawn(function()
		Line = P.try(Function, table.unpack(Arguments, 1, Arguments.n))
	end)
	for _ = 1, 120 do
		if Line ~= "waiting" then
			break
		end
		task.wait()
	end
	return Line
end
local function Feedback()
	print("feedback " .. Within(function()
		return SocialService:PromptFeedbackSubmissionAsync()
	end))
	print("feedback number options " .. Within(function()
		return SocialService:PromptFeedbackSubmissionAsync(5)
	end))
end
local function SelfView()
	print("show self view " .. P.try(function()
		return SocialService:ShowSelfView()
	end))
	print("show self view top left " .. P.try(function()
		return SocialService:ShowSelfView(Enum.SelfViewPosition.TopLeft)
	end))
	print("show self view number " .. P.try(function()
		return SocialService:ShowSelfView(99)
	end))
	print("show self view other enum " .. P.try(function()
		return SocialService:ShowSelfView(Enum.KeyCode.A)
	end))
	print("hide self view " .. P.try(function()
		return SocialService:HideSelfView()
	end))
end
local function Party()
	for _, Id in { "", "not-a-party" } do
		print("party [" .. Id .. "] " .. Within(function()
			return #SocialService:GetPartyAsync(Id)
		end))
	end
	print("party none " .. Within(function()
		return SocialService:GetPartyAsync()
	end))
end
--- server
local Player = P.player()
local Closed = 0
print("share sheet connect " .. P.try(function()
	SocialService.ShareSheetClosed:Connect(function()
		Closed += 1
	end)
	return "done"
end))
print("link sharing no player " .. Within(function()
	return SocialService:PromptLinkSharingAsync(nil)
end))
print("link sharing part " .. Within(function()
	return SocialService:PromptLinkSharingAsync(Instance.new("Part"))
end))
print("link sharing number options " .. Within(function()
	return SocialService:PromptLinkSharingAsync(Player, 5)
end))
Party()
SelfView()
Feedback()
P.meet("ready")
P.meet("done")
print("share sheet closed " .. Closed)
--- client
local Player = P.player()
P.meet("ready")
print("link sharing " .. Within(function()
	return SocialService:PromptLinkSharingAsync(Player)
end))
print("share sheet connect " .. P.try(function()
	SocialService.ShareSheetClosed:Connect(function() end)
	return "done"
end))
Party()
SelfView()
Feedback()
P.meet("done")
