-- Whether a connection to one of RunService's frame events, made or ended in the handler of another, counts in the same frame: the frames
-- are told apart by a Heartbeat handler that was there before. (A client's render step isn't in it: where it comes among the simulation
-- steps changes from frame to frame. gui_layout_read_points.luau has PreRender's handlers taken as RenderStepped fires.)
P.sync()
local RunService = game:GetService("RunService")
local Names = { "PreAnimation", "Stepped", "PreSimulation", "PostSimulation", "Heartbeat" }
local Frame = 0
RunService.Heartbeat:Connect(function()
	Frame += 1
end)
for _ = 1, 3 do
	task.wait()
end
local function Until(Done)
	local Limit = os.clock() + 5
	while not Done() and os.clock() < Limit do
		task.wait()
	end
end
-- the order the events' handlers run in, from one Heartbeat to the next
do
	local Order, Connections, From = {}, {}, nil
	for _, Name in Names do
		table.insert(Connections, RunService[Name]:Connect(function()
			if Name == "Heartbeat" and not From then
				From = Frame
			elseif From and Frame <= From + 1 and #Order < #Names then
				table.insert(Order, Name)
			end
		end))
	end
	Until(function() return From and Frame > From + 1 end)
	for _, Connection in Connections do
		Connection:Disconnect()
	end
	print("order:", table.concat(Order, " "))
end
for _, First in Names do
	for _, Last in Names do
		if First ~= Last then
			local Made, Ran
			RunService[First]:Once(function()
				Made = Frame
				RunService[Last]:Once(function()
					Ran = Frame
				end)
			end)
			Until(function() return Ran end)
			-- and one that was there, ended by the other's handler
			local Ended, After = nil, false
			local Connection
			Connection = RunService[Last]:Connect(function()
				if Ended == Frame then
					After = true
				end
			end)
			RunService[First]:Once(function()
				Ended = Frame
				Connection:Disconnect()
			end)
			local Start = Frame
			Until(function() return Frame > Start + 3 end)
			print(`{Last}, connected in {First}'s handler: runs {if Ran == Made then "in this frame" elseif Ran then "in a later one" else "never"}; disconnected there: {if After then "still runs" else "runs no more"}`)
		end
	end
end
