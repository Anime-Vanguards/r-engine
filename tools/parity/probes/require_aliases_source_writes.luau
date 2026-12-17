-- parity: identity=4
-- What a `.config` ModuleScript's aliases do when its Source is written (require_aliases's other cases run at a game script's
-- identity): a changed source applies to the next require, a source that returns no table falls back to the config above, and a
-- config's source runs once per text, again for a text it ran before. Writing Source needs identity 4.
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local function Folder(Name, Parent)
	local F = Instance.new("Folder")
	F.Name = Name
	F.Parent = Parent
	return F
end
local function Make(Name, Source, Parent, Class)
	local Script = Instance.new(Class or "ModuleScript")
	Script.Name = Name
	Script.Source = Source
	Script.Parent = Parent
	return Script
end
local function Clean(Text)
	return (string.gsub(tostring(Text), "0x%x+", "ADDR"))
end
local function Try(Function, ...)
	local Results = table.pack(pcall(Function, ...))
	return (if Results[1] then "ok " else "error ") .. Clean(P.err(Results[2]))
end
local CallerSource = "return function(p) return require(p) end"
local function Caller(Parent, Name)
	return require(Make(Name or "Caller", CallerSource, Parent))
end
local function Aliases(Body)
	return "return { luau = { aliases = { " .. Body .. " } } }"
end
-- libraries that return their own name, to tell which alias a require took
local function Libs(Parent, ...)
	for _, Name in { ... } do
		Make("A", "return '" .. Name .. "'", Folder(Name, Parent))
	end
end

-- (the config above, as require_aliases has it)
local Root = Folder("ParityAlias", ReplicatedStorage)
Libs(Root, "RootLib", "Second")
Make(".config", Aliases([[Lib = "./RootLib", One = "./RootLib/A", Here = "./", Up = "../", Abs = "@game/ReplicatedStorage/ParityAlias/RootLib", Miss = "./Missing/Deep"]]), Root)

-- a config's source applies to the next require
do
	local C = Folder("Reread", Root)
	Libs(C, "InnerLib", "SecondLib")
	local Cfg = Make(".config", Aliases([[Lib = "./InnerLib"]]), C)
	local Mover = Caller(C)
	local function Step(Label)
		print(Label .. ": " .. Try(Mover, "@Lib/A"))
	end
	Step("first")
	Cfg.Source = Aliases([[Lib = "./SecondLib"]])
	Step("source changed")
	Cfg.Source = "return 5"
	Step("source invalid")
	Cfg.Source = Aliases([[Lib = "./InnerLib"]])
	Step("source back")
end

-- a config's source runs once per text
do
	local C = Folder("Once", Root)
	Libs(C, "InnerLib")
	local Source = [[return { luau = { aliases = { Lib = "./InnerLib" .. tostring(os.clock()) .. tostring(math.random()) } } }]]
	local Cfg = Make(".config", Source, C)
	local Once = Caller(C)
	local function Seen(Call_)
		return string.match(Try(Call_ or Once, "@Lib/A"), "InnerLib[%d%.]+")
	end
	local First = Seen()
	Cfg.Source = Source
	print("the same source set " .. tostring(Seen() == First))
	Cfg.Source = Source .. " "
	local Second = Seen()
	print("a changed source " .. tostring(Second ~= First))
	Cfg.Source = Source
	print("the text again " .. tostring(Seen() == First))
	Cfg.Source = Source .. " "
	print("the other text again " .. tostring(Seen() == Second))
	Cfg.Name = "x"
	Cfg.Name = ".config"
	print("renamed away and back " .. tostring(Seen() == Second))
	local Clone = Cfg:Clone()
	Cfg:Destroy()
	Clone.Parent = C
	print("a clone " .. tostring(Seen() == Second))
end
Root:Destroy()
