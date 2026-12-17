-- parity: loopback web
-- Prompts to join a group, to take notifications, to invite, to answer an event and to see an experience, as Roblox's reference states
-- them (expected/loopback/docs_web_prompts.txt names the pages).
-- The answers come from a made-up client profile, web-profile.json (`loopback web`): no real user, group or item, and no request.
-- members: GroupService:PromptJoinAsync, ExperienceNotificationService:CanPromptOptInAsync, ExperienceNotificationService:PromptOptIn
-- members: ExperienceNotificationService.OptInPromptClosed, SocialService:CanSendGameInviteAsync, SocialService:PromptGameInvite
-- members: SocialService.GameInvitePromptClosed, SocialService:PromptRsvpToEventAsync, TeleportService:PromptExperienceDetailsAsync
-- the next firing of an event: called after what makes it fire, it gives the arguments (nothing after 5 s)
local function Next(Event)
	local Got
	local Connection = Event:Connect(function(...)
		Got = Got or table.pack(...)
	end)
	return function()
		for _ = 1, 100 do
			if Got then
				break
			end
			task.wait(0.05)
		end
		Connection:Disconnect()
		if Got then
			return table.unpack(Got, 1, Got.n)
		end
		return nil
	end
end
--- client
local Player = P.player()
local Groups, Social = game:GetService("GroupService"), game:GetService("SocialService")
-- "indicating the player's group membership status after the prompt is closed"; "If the player successfully joins, any cached results from
-- GroupService:GetRolesInGroupAsync(), Player:GetRankInGroupAsync(), and Player:GetRoleInGroupAsync() [...] will be cleared"
print("not in it", Player:IsInGroupAsync(970000003), Player:GetRoleInGroupAsync(970000003))
print("joins", Groups:PromptJoinAsync(970000003))
print("in it", Player:IsInGroupAsync(970000003), Player:GetRoleInGroupAsync(970000003))
-- "The player was already a member of the group."
print("a member", Groups:PromptJoinAsync(970000001))
-- "If the player closes the prompt without joining, this will return GroupMembershipStatus.None"; "The group must exist"
print("closes it", Groups:PromptJoinAsync(970000004), Player:IsInGroupAsync(970000004))
print("no such group", Groups:PromptJoinAsync(970000099))

-- "returns `true` if the local player can be prompted to enable notifications", which depends on "whether they've already enabled
-- notifications for your experience"; "This event fires when the local player closes a prompt"
local Notify = game:GetService("ExperienceNotificationService")
print("can be asked", Notify:CanPromptOptInAsync())
local Closed = 0
Notify.OptInPromptClosed:Connect(function()
	Closed += 1
end)
Notify:PromptOptIn()
print("open", Closed)
task.wait(2)
print("closed", Closed, "can be asked", Notify:CanPromptOptInAsync())

-- "used to check whether the sender can invite that specific recipient"; recipientIds "No longer populated; an empty array."
print("can invite", Social:CanSendGameInviteAsync(Player), Social:CanSendGameInviteAsync(Player, 900000002), Social:CanSendGameInviteAsync(Player, 900000003))
local Invited = Next(Social.GameInvitePromptClosed)
Social:PromptGameInvite(Player)
local Who, Recipients = Invited()
print("invite closed", Who == Player, typeof(Recipients), #Recipients)

-- "Returns a RsvpStatus indicating the player's new RSVP status after the prompt is closed. If the player closes the prompt without
-- changing their RSVP status, this will return RsvpStatus.None or their old RsvpStatus"; "If the event has already started, this method
-- will return an error."
print("rsvp before", Social:GetEventRsvpStatusAsync("9100000000000000001"))
print("rsvp", Social:PromptRsvpToEventAsync("9100000000000000001"), Social:GetEventRsvpStatusAsync("9100000000000000001"))
print("rsvp unchanged", Social:PromptRsvpToEventAsync("9100000000000000002"))
print("rsvp started", (pcall(Social.PromptRsvpToEventAsync, Social, "9100000000000000003")))

-- "The player clicked the Join button in the experience details prompt", "The player dismissed the experience details prompt"
local Teleport = game:GetService("TeleportService")
print("details", Teleport:PromptExperienceDetailsAsync(Player, 920000002), Teleport:PromptExperienceDetailsAsync(Player, 920000003))
