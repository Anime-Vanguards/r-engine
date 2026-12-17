-- The User datatype as Roblox's reference states it (expected/docs_user.txt names the pages): fromId "using the current
-- experience as the domain", its Id, DomainType and DomainId ("for Experience, this is the universe ID"), and ToString's string,
-- which fromString makes the User of again (the item's name in lower case: the page writes Experience, Studio's reflection
-- EXPERIENCE)
-- members: User.fromId, User.fromString, User.Id, User.DomainType, User.DomainId, User:ToString
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Id = 9007199254740000
Show("from-id", function()
	local Made = User.fromId(Id)
	return `{typeof(Made)} id {Made.Id == Id} {string.lower(Made.DomainType.Name)} this experience's {Made.DomainId == game.GameId}`
end)
Show("round-trip", function()
	local Made = User.fromId(Id)
	local Text = Made:ToString()
	local Back = User.fromString(Text)
	return `{type(Text)} id {Back.Id == Id} domain {Back.DomainType == Made.DomainType and Back.DomainId == Made.DomainId} the same text {Back:ToString() == Text}`
end)
Show("url-safe", function()
	return string.match(User.fromId(Id):ToString(), "^[%w%-%._~]+$") ~= nil
end)
