-- Which entry a server's Translator:Translate takes for an instance: tables whose entries for one Source differ only by Context, each
-- table one entry away from another, in both orders of adding. The one that shares the most bytes at its end with the instance's full
-- name is taken, and of those alike the greatest by its bytes; game's follows the place's name, so it is not asked for here.
-- members: Translator:Translate
local Contexts = { { "workspace", workspace }, { "ServerScriptService", game:GetService("ServerScriptService") }, { "ReplicatedStorage", game:GetService("ReplicatedStorage") } }
local Loose = Instance.new("Folder")
Loose.Name = "Loose"
table.insert(Contexts, { "loose", Loose })
local Inside = Instance.new("Folder")
Inside.Name = "Inside"
Inside.Parent = workspace
table.insert(Contexts, { "inside", Inside })
local Named = Instance.new("Folder")
Named.Name = "Workspace"
table.insert(Contexts, { "loose-named-Workspace", Named })

local Name = game.Name
local function Table(Label, List)
	for _, Order in { "given", "reversed" } do
		local Entries = {}
		for Index, Text in List do
			-- (<game>: the DataModel's own name as a Context)
			local Context = if Text == "<game>" then Name else Text
			Text = if Text == "" then "none" else Text
			local Entry = { Source = "Bye", Context = Context, Values = { ["es-es"] = Text } }
			if Order == "given" then
				Entries[Index] = Entry
			else
				Entries[#List - Index + 1] = Entry
			end
		end
		local Made = Instance.new("LocalizationTable")
		local Ok, Why = pcall(Made.SetEntries, Made, Entries)
		if not Ok then
			print(Label .. " " .. Order .. " error " .. tostring(Why))
			continue
		end
		local Translator = Made:GetTranslator("es-es")
		local Out = {}
		for _, Context in Contexts do
			local Found, Answer = pcall(Translator.Translate, Translator, Context[2], "Bye")
			table.insert(Out, Context[1] .. "=" .. (if Found then tostring(Answer) else "error " .. tostring(Answer)))
		end
		print(Label .. " " .. Order .. " " .. table.concat(Out, " | "))
	end
end
-- one entry
for _, Context in { "Workspace", "workspace", "Game", "game", "DataModel", "ServerScriptService", "aaa", "zzz", "" } do
	Table("one [" .. Context .. "]", { Context })
end
Table("one [<game>]", { "<game>" })
-- two: the Workspace's against another
for _, Context in { "", "aaa", "zzz", "Game", "game", "DataModel", "ServerScriptService", "Loose", "X.Workspace", "Workspace.Inside" } do
	Table("Workspace+[" .. Context .. "]", { "Workspace", Context })
end
Table("Workspace+[<game>]", { "Workspace", "<game>" })
-- without the Workspace's
Table("none+aaa", { "", "aaa" })
Table("none+zzz", { "", "zzz" })
Table("aaa+zzz", { "aaa", "zzz" })
Table("none+aaa+zzz", { "", "aaa", "zzz" })
Table("none+<game>", { "", "<game>" })
-- the earlier recording's contexts, then with one taken out at a time
local Earlier = { "Gui.Label", "X.Label", "Label", "Workspace", "", "aaa" }
Table("earlier", Earlier)
for Out = 1, #Earlier do
	local Rest = table.clone(Earlier)
	local Gone = table.remove(Rest, Out)
	Table("earlier without [" .. Gone .. "]", Rest)
end
-- by length and by alphabet, the Workspace's name's length and place in both
Table("lengths", { "a", "bb", "ccccccccc", "dddddddddddd" })
Table("lengths-turned", { "d", "cc", "bbbbbbbbb", "aaaaaaaaaaaa" })
Table("longest", { "Workspace", "Workspaces", "WorkspaceWorkspace" })
print("done")
