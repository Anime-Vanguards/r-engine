-- The order a collection (CollectionService:CreateCollection) keeps its members in once some have left and others joined, as ForEach
-- visits them and as Destroy's OnRemoved calls them, and where OnChanged falls among a member's own Changed handlers connected
-- before, while and after it was a member.
-- members: CollectionService:CreateCollection, Collection:ForEach, Collection:Destroy
local CollectionService = game:GetService("CollectionService")
local Log = {}
local function Flush(Label)
	task.wait()
	print(Label .. " " .. table.concat(Log, " "))
	table.clear(Log)
end
local function Visit(Handle, Label)
	local Seen = {}
	local Ok, Problem = pcall(function()
		Handle:ForEach(function(Item)
			table.insert(Seen, Item.Name)
		end)
	end)
	print(Label .. " each " .. (if Ok then table.concat(Seen, "") else "error " .. tostring(Problem)))
end
local Made = {}
local function Part(Name, Parent)
	local Piece = Instance.new("Part")
	Piece.Name = Name
	Piece.Anchored = true
	Piece:AddTag("Order")
	Piece.Parent = Parent
	Made[Name] = Piece
	return Piece
end
-- each case: the members there at the start, then steps: "-X" takes X out, "+X" puts it in (made if new), "|" lets a frame pass
for Index, Case in {
	{ "abcdef", "" },
	{ "", "+a+b+c+d" },
	{ "", "+a|+b|+c|+d|" },
	{ "ab", "-a|+a|" },
	{ "abc", "-a|+a|" },
	{ "abc", "-b|+b|" },
	{ "abc", "-c|+c|" },
	{ "abcd", "-a|-c|+c|+a|" },
	{ "abcd", "-a|-c|+a|+c|" },
	{ "abcd", "-a-c|+x|+y|" },
	{ "abcd", "-c-a|+x|+y|" },
	{ "abcd", "-b|+x|+y|" },
	{ "abcd", "-b|" },
	{ "abcd", "-a-b-c|+x|" },
	{ "abcd", "-a-b-c-d|+x|+y|+z|" },
	{ "abcdef", "-b-d|+x+y+z|" },
} do
	local Root = Instance.new("Folder")
	Root.Name = "OrderRoot"
	Root.Parent = workspace
	table.clear(Made)
	for Letter in string.gmatch(Case[1], ".") do
		Part(Letter, Root)
	end
	local Handle: any = CollectionService:CreateCollection(".Order", Root)
	Handle.OnRemoved = function(Item)
		table.insert(Log, "-" .. Item.Name)
	end
	Handle.OnAdded = function(Item)
		table.insert(Log, "+" .. Item.Name)
	end
	task.wait()
	for Sign, Letter in string.gmatch(Case[2], "([%+%-|])(%a?)") do
		if Sign == "|" then
			task.wait()
		elseif Sign == "-" then
			Made[Letter].Parent = nil
		elseif Made[Letter] then
			Made[Letter].Parent = Root
		else
			Part(Letter, Root)
		end
	end
	local Label = "order " .. Index .. " " .. Case[1] .. " " .. Case[2]
	Flush(Label .. " calls")
	Visit(Handle, Label)
	Handle:Destroy()
	Flush(Label .. " destroy")
	for _, Piece in Made do
		Piece:Destroy()
	end
	Root:Destroy()
	task.wait()
end

-- OnChanged among the member's own handlers
local function Handlers(Piece, Label)
	Piece.Changed:Connect(function(Property)
		table.insert(Log, Label .. "." .. Property)
	end)
end
for Index, Steps in {
	-- c: connect a handler, i: into the root, o: out of it, m: the collection made, n: a Name write, t: the tag off and on, w: a frame
	"c i m w n", "i m w c n", "i m c w n", "i c m w c n", "m c i w n", "m i w c n", "m i c w n", "m c i w c n", "m c i c w n",
	"i m w c o w i w n", "i m w c t w n", "i c m w c w o w c i w c n", "m c i n", "i m c n",
} do
	local Root = Instance.new("Folder")
	Root.Parent = workspace
	local Piece = Part("p", nil)
	local Handle: any
	local Count = 0
	for Step in string.gmatch(Steps, "%a") do
		if Step == "c" then
			Count += 1
			Handlers(Piece, "h" .. Count)
		elseif Step == "i" then
			Piece.Parent = Root
		elseif Step == "o" then
			Piece.Parent = nil
		elseif Step == "m" then
			Handle = CollectionService:CreateCollection(".Order", Root)
			Handle.OnChanged = function(_, Property)
				table.insert(Log, "ON." .. tostring(Property))
			end
		elseif Step == "n" then
			table.insert(Log, "/")
			Piece.Name = "q"
		elseif Step == "t" then
			Piece:RemoveTag("Order")
			Piece:AddTag("Order")
		else
			task.wait()
		end
	end
	Flush("changed " .. Index .. " [" .. Steps .. "]")
	Handle:Destroy()
	Piece:Destroy()
	Root:Destroy()
	task.wait()
	table.clear(Log)
end
print("done")
