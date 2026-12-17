-- InsertService:CreateMeshPartAsync's argument checks, made as argument_checks_emulated.luau makes them (called with nothing,
-- then parameter by parameter with nil and with a value its type refuses), in a probe of its own: its valid ContentId names an
-- asset, which keeps it out of the Studio recordings of argument_checks_emulated.
local Server = game:GetService("RunService"):IsServer()
local function Run(Method, Object, Arguments, Count)
	local Result = nil
	local Thread = task.spawn(function()
		local Results = table.pack(pcall(Method, Object, table.unpack(Arguments, 1, Count)))
		if Results[1] then
			local Parts = {}
			for Index = 2, Results.n do
				table.insert(Parts, typeof(Results[Index]))
			end
			Result = "ok(" .. table.concat(Parts, ",") .. ")"
		else
			Result = tostring(Results[2])
		end
	end)
	if Result == nil then
		Result = "yield"
		pcall(task.cancel, Thread)
	end
	return (string.gsub(Result, "\n", "\\n"))
end
local function Class(Owner, Name, Body)
	local Ok, Object = pcall(game.GetService, game, Name)
	Object = if Ok then Object else nil
	if not Object then
		print("unreached " .. Owner)
		return
	end
	Body(function(Method, Params)
		local Function = Object[Method]
		local Out = { Owner .. "." .. Method, "c0: " .. Run(Function, Object, {}, 0) }
		local Count = #Params
		for Index = Count, 1, -1 do
			-- (the parameters before it given what no cast takes, those after it what one takes)
			local Arguments, Skip = {}, false
			for At = 1, Count do
				if At < Index then
					Arguments[At] = Params[At][3]()
				elseif At > Index then
					Arguments[At] = Params[At][2]()
					Skip = Skip or (Server and Params[At][1] == "Player")
				end
			end
			table.insert(Out, `n{Index}: ` .. (if Skip then "skip" else Run(Function, Object, Arguments, Count)))
			Arguments[Index] = Params[Index][3]()
			if Arguments[Index] ~= nil then
				table.insert(Out, `b{Index}: ` .. (if Skip then "skip" else Run(Function, Object, Arguments, Count)))
			end
		end
		print(table.concat(Out, " | "))
	end)
end
Class("InsertService", "InsertService", function(Test)
	Test("CreateMeshPartAsync", {{"ContentId", function() return "rbxassetid://1" end, function() return 5 end}, {"Enum", function() return Enum.CollisionFidelity:GetEnumItems()[1] end, function() return "no such item" end}, {"Enum", function() return Enum.RenderFidelity:GetEnumItems()[1] end, function() return "no such item" end}})
end)
