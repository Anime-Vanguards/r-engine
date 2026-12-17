-- parity: loopback web
-- Groups, as Roblox's reference states them (expected/loopback/docs_web_groups.txt names the pages).
-- The answers come from a made-up client profile, web-profile.json (`loopback web`): no real user, group or item, and no request.
-- members: GroupService:GetGroupsAsync, GroupService:GetRolesInGroupAsync, GroupService:GetGroupInfoAsync, GroupService:GetAlliesAsync, GroupService:GetEnemiesAsync, Player:IsInGroupAsync
local Groups = game:GetService("GroupService")
local Player = P.player()
-- "The list returned will include an entry for every group the player is a member of"; IsPrimary: "A boolean indicating if this is
-- the player's primary group"
local List = Groups:GetGroupsAsync(Player.UserId)
table.sort(List, function(A, B)
	return A.Id < B.Id
end)
for _, Group in List do
	print("member of", Group.Id, Group.Name, Group.IsPrimary)
end
-- "asking whether a player is a member of a group, given the ID of that group"
print("in group", Player:IsInGroupAsync(970000001), Player:IsInGroupAsync(970000002), Player:IsInGroupAsync(970000003))
-- "The `Roles` array is ordered from the highest role to the lowest role. Only public roles are included." (the profile's first role
-- is not public)
local function Roles(GroupId)
	local Answer = Groups:GetRolesInGroupAsync(Player.UserId, GroupId)
	local Names = {}
	for _, Role in Answer.Roles do
		table.insert(Names, `{Role.Name}:{Role.Rank}`)
	end
	return Answer.IsMember, #Names, if #Names > 0 then table.concat(Names, " ") else "none"
end
print("roles", Roles(970000001))
-- "empty if not a member or no non-base roles"
print("no member's roles", Roles(970000003))
-- "return only the member's highest public role"
print("rank and role", Player:GetRankInGroupAsync(970000001), Player:GetRoleInGroupAsync(970000001))
print("no member's", Player:GetRankInGroupAsync(970000003), Player:GetRoleInGroupAsync(970000003))
-- "if a group has no owner the Owner field will be set to `nil`"
print("owner", Groups:GetGroupInfoAsync(970000001).Owner.Name, Groups:GetGroupInfoAsync(970000004).Owner)
-- GetAlliesAsync and GetEnemiesAsync: "a list of group information tables, mirroring the format of those returned by
-- GroupService:GetGroupInfoAsync()", in a StandardPages object, whose IsFinished is "Whether or not the current page is the last page
-- available."
local function Same(A, B)
	if type(A) ~= "table" or type(B) ~= "table" then
		return A == B
	end
	for Key, Value in A do
		if not Same(Value, B[Key]) then
			return false
		end
	end
	for Key in B do
		if A[Key] == nil then
			return false
		end
	end
	return true
end
for _, Method in { "GetAlliesAsync", "GetEnemiesAsync" } do
	local Pages = Groups[Method](Groups, 970000001)
	local Infos = Pages:GetCurrentPage()
	table.sort(Infos, function(A, B)
		return A.Id < B.Id
	end)
	for _, Info in Infos do
		print(Method, Info.Id, Info.Name, "as GetGroupInfoAsync", Same(Info, Groups:GetGroupInfoAsync(Info.Id)))
	end
	print(Method, #Infos, Pages.IsFinished)
end
print("no allies", #Groups:GetAlliesAsync(970000004):GetCurrentPage())
