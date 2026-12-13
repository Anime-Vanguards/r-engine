-- print and warn of a value whose __tostring yields (task.wait, coroutine.yield): what the call answers, whether the
-- __tostring goes on after its yield, and what is logged, called in pcall and unprotected on a spawned thread; tostring for
-- comparison. The real print and warn are the environment's (the harness's print is a collector).
local LogService = game:GetService("LogService")
local Env = getfenv(1)
local RealPrint, RealWarn = Env.print, Env.warn
P.sync()
local Escaped = string.gsub(P.chunk(), "[%^%$%(%)%%%.%[%]%*%+%-%?]", "%%%0")
local Seen = {}
local Listener = LogService.MessageOut:Connect(function(Message, Kind)
	local Text = string.split(Message, "\n")[1]
	if Kind == Enum.MessageType.MessageError or Kind == Enum.MessageType.MessageWarning or string.find(Text, "yield-marker", 1, true) then
		Text = string.gsub(Text, Escaped .. ":(%d+):", function(Line)
			return "@" .. (tonumber(Line) - P.base) .. ":"
		end)
		table.insert(Seen, Kind.Name .. " " .. Text)
	end
end)
local function Logged()
	for _ = 1, 4 do
		task.wait()
	end
	local Text = table.concat(Seen, " | ")
	table.clear(Seen)
	return "[" .. Text .. "]"
end

local Notes = {}
local function Note(Text)
	table.insert(Notes, Text)
end
local function Taken()
	local Text = table.concat(Notes, ", ")
	table.clear(Notes)
	return Text
end
local Yields = {
	{ "task.wait", function()
		task.wait()
	end },
	{ "coroutine.yield", function()
		coroutine.yield()
	end },
}
local Outputs = { { "print", RealPrint }, { "warn", RealWarn }, { "tostring", tostring } }

for _, Yield in Yields do
	for _, Output in Outputs do
		local Name = Output[1] .. "/" .. Yield[1]
		local Value = setmetatable({}, {
			__tostring = function()
				Note("before")
				Yield[2]()
				Note("after")
				return "yield-marker " .. Name
			end,
		})
		-- in pcall, on a thread of its own
		local Result = "pending"
		task.spawn(function()
			Result = P.try(Output[2], Value)
		end)
		Note("spawn returned")
		task.wait(0.1)
		print(Name .. " pcall: " .. Result .. " {" .. Taken() .. "} " .. Logged())
		-- unprotected
		local Thread = task.spawn(function()
			Output[2](Value)
			Note("went on")
		end)
		Note("spawn returned")
		task.wait(0.1)
		print(Name .. " bare: " .. coroutine.status(Thread) .. " {" .. Taken() .. "} " .. Logged())
	end
end

Listener:Disconnect()
