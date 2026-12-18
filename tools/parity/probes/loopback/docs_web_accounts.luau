-- parity: loopback web
-- Names, user ids, a long friends list and an account's age, as Roblox's reference states them.
-- The answers come from a made-up client profile, web-profile.json (`loopback web`): no real user, and no request.
-- members: Players:GetNameFromUserIdAsync, Players:GetUserIdFromNameAsync, Players:GetFriendsAsync, Player.AccountAge
local Players = game:GetService("Players")
local function Refused(...)
	return if pcall(...) then "answered" else "error"
end
local function Report(Side)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetNameFromUserIdAsync: "This method errors if no account exists with the given UserId."
	print("name of 900000009: " .. Players:GetNameFromUserIdAsync(900000009) .. ", of 900000077: " .. Refused(Players.GetNameFromUserIdAsync, Players, 900000077))
	-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetUserIdFromNameAsync: "This method errors if no account exists with the given username."
	print("id of FakeOwner: " .. P.num(Players:GetUserIdFromNameAsync("FakeOwner")) .. ", of NobodyIsCalledThis: " .. Refused(Players.GetUserIdFromNameAsync, Players, "NobodyIsCalledThis"))
end
--- server
local Player = P.player()
P.meet("ready")
Report()
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#AccountAge: "This property describes how long ago a player's account was registered in days."
local Registered = DateTime.fromIsoDate("2021-02-03T04:05:06Z").UnixTimestamp
print("AccountAge is the whole days since the account was registered: " .. tostring(Player.AccountAge == math.floor((os.time() - Registered) / 86400)))
P.meet("done")
--- client
P.meet("ready")
Report()
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetFriendsAsync: "object which contains information for all of the given user's friends"
-- docs: https://create.roblox.com/docs/reference/engine/classes/FriendPages#FriendPages: "The current display name of the friend.", "The user ID of the friend.", "The username of the friend."
-- docs: https://create.roblox.com/docs/reference/engine/classes/Pages#IsFinished: "Whether or not the current page is the last page available."
-- docs: https://create.roblox.com/docs/reference/engine/classes/Pages#AdvanceToNextPageAsync: "Iterates to the next page in the pages object, if possible."
local Pages = Players:GetFriendsAsync(Players.LocalPlayer.UserId)
local Seen, Count, Numbers, Early = {}, 0, 0, 0
while true do
	Numbers += 1
	for _, Friend in Pages:GetCurrentPage() do
		if not Seen[Friend.Id] then
			Count += 1
		end
		Seen[Friend.Id] = `{Friend.Username} {Friend.DisplayName}`
	end
	if Pages.IsFinished then
		break
	end
	Early += 1
	Pages:AdvanceToNextPageAsync()
end
print("friends on all pages: " .. Count .. ", more than one page: " .. tostring(Numbers > 1) .. ", IsFinished on the last page alone: " .. tostring(Early == Numbers - 1))
print("900000002: " .. tostring(Seen[900000002]) .. ", 900000156: " .. tostring(Seen[900000156]))
P.meet("done")
