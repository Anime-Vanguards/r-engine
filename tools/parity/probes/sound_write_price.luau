-- What a Sound's writes cost against a write that changes nothing, on a Sound with no asset playing, paused and stopped, in a client and a
-- server (cost.rs SOUND_TIME_POSITION_WRITE, sound_write, numeric_string): os.clock around loops of two writes, every price as a multiple of a "quiet write", one that changes
-- nothing (Volume written the value it holds), timed in the same run: seconds follow the computer, these ratios don't.
-- A TimePosition write costs a seek whatever it stores (the value it holds too, without Changed): 6 to 10 quiet writes. A PlaybackSpeed
-- write that stores nothing new (the value it holds, 100 held at 20, NaN) costs a quiet write, as a TimePosition of NaN does. Volume and
-- Looped cost a client about 2 and a server about 4, the roll-off distances 2.5 and 5.7, Name 4.3 and 6.3. (A heard Sound's prices need an
-- asset: src/world/sound_tests.rs.)
P.sync()
local S = Instance.new("Sound")
S.Parent = workspace
local Rounds = {
	empty = function(N)
		local T = os.clock()
		for _ = 1, N do
		end
		return os.clock() - T
	end,
	quiet = function(N)
		local T = os.clock()
		for _ = 1, N do
			S.Volume = 0.5
			S.Volume = 0.5
		end
		return os.clock() - T
	end,
	tp = function(N)
		local T = os.clock()
		for _ = 1, N do
			S.TimePosition = 0.1
			S.TimePosition = 0.2
		end
		return os.clock() - T
	end,
	tpHeld = function(N)
		local T = os.clock()
		for _ = 1, N do
			S.TimePosition = 0.1
			S.TimePosition = 0.1
		end
		return os.clock() - T
	end,
	tpNan = function(N)
		local T = os.clock()
		for _ = 1, N do
			S.TimePosition = 0 / 0
			S.TimePosition = 0 / 0
		end
		return os.clock() - T
	end,
	speed = function(N)
		local T = os.clock()
		for _ = 1, N do
			S.PlaybackSpeed = 1
			S.PlaybackSpeed = 1.25
		end
		return os.clock() - T
	end,
	speedHeld = function(N)
		local T = os.clock()
		for _ = 1, N do
			S.PlaybackSpeed = 1
			S.PlaybackSpeed = 1
		end
		return os.clock() - T
	end,
	speedHigh = function(N)
		local T = os.clock()
		for _ = 1, N do
			S.PlaybackSpeed = 100
			S.PlaybackSpeed = 100
		end
		return os.clock() - T
	end,
	speedNan = function(N)
		local T = os.clock()
		for _ = 1, N do
			S.PlaybackSpeed = 0 / 0
			S.PlaybackSpeed = 0 / 0
		end
		return os.clock() - T
	end,
	volume = function(N)
		local T = os.clock()
		for _ = 1, N do
			S.Volume = 0.5
			S.Volume = 0.6
		end
		return os.clock() - T
	end,
	volumeText = function(N)
		local T = os.clock()
		for _ = 1, N do
			S.Volume = "0.5"
			S.Volume = "0.6"
		end
		return os.clock() - T
	end,
	tpText = function(N)
		local T = os.clock()
		for _ = 1, N do
			S.TimePosition = "0.1"
			S.TimePosition = "0.2"
		end
		return os.clock() - T
	end,
	looped = function(N)
		local T = os.clock()
		for _ = 1, N do
			S.Looped = true
			S.Looped = false
		end
		return os.clock() - T
	end,
	rollOff = function(N)
		local T = os.clock()
		for _ = 1, N do
			S.RollOffMaxDistance = 1000
			S.RollOffMaxDistance = 2000
		end
		return os.clock() - T
	end,
	name = function(N)
		local T = os.clock()
		for _ = 1, N do
			S.Name = "a"
			S.Name = "b"
		end
		return os.clock() - T
	end,
}
-- what one write of each row costs, in quiet writes: the least of 40 samples of about 0.4 ms each less an empty loop's, the rows sampled
-- in turn, so all of them share the computer's fast and slow moments and its speed drops out
local function Prices(Names)
	local Count, Least = {}, {}
	table.insert(Names, "empty")
	table.insert(Names, "quiet")
	for _, Name in Names do
		Rounds[Name](50)
		Count[Name] = math.clamp(math.floor(0.0004 / math.max(Rounds[Name](100) / 100, 1e-9)), 50, 4000)
		Least[Name] = math.huge
	end
	for _ = 1, 40 do
		task.wait()
		for _, Name in Names do
			Least[Name] = math.min(Least[Name], Rounds[Name](Count[Name]) / Count[Name])
		end
	end
	local Price = {}
	for _, Name in Names do
		Price[Name] = (Least[Name] - Least.empty) / (Least.quiet - Least.empty)
	end
	return Price
end
local function Report(State)
	local Price = Prices({ "tp", "tpHeld", "tpNan", "speed", "speedHeld", "speedHigh", "speedNan", "volume", "volumeText", "tpText", "looped", "rollOff", "name" })
	S.PlaybackSpeed = 1
	print(State, "Playing", S.Playing, "IsLoaded", S.IsLoaded)
	print(State, "TimePosition write dearer than three quiet writes", Price.tp > 3)
	print(State, "TimePosition write under fifteen quiet writes", Price.tp < 15)
	print(State, "TimePosition written the value it holds dearer than three quiet writes", Price.tpHeld > 3)
	print(State, "TimePosition written NaN under 1.6 quiet writes", Price.tpNan < 1.6)
	print(State, "TimePosition write dearer than a PlaybackSpeed write", Price.tp > Price.speed)
	print(State, "PlaybackSpeed write dearer than 1.5 quiet writes", Price.speed > 1.5)
	print(State, "PlaybackSpeed write cheaper than a TimePosition write of the value it holds by 1.7 quiet writes", Price.tpHeld - Price.speed > 1.7)
	print(State, "PlaybackSpeed written the value it holds under 1.6 quiet writes", Price.speedHeld < 1.6)
	print(State, "PlaybackSpeed written 100 again under 1.6 quiet writes", Price.speedHigh < 1.6)
	print(State, "PlaybackSpeed written NaN under 1.6 quiet writes", Price.speedNan < 1.6)
	print(State, "Volume write cheaper than a RollOffMaxDistance write by a quiet write", Price.rollOff - Price.volume > 1)
	print(State, "Volume write cheaper than a Name write", Price.volume < Price.name)
	print(State, "Looped write cheaper than a RollOffMaxDistance write", Price.looped < Price.rollOff)
	print(State, "Volume write dearer than 2.8 quiet writes", Price.volume > 2.8)
	-- (a numeric string's parse costs more than a number)
	print(State, "TimePosition written as a string dearer than as a number", Price.tpText > Price.tp)
	print(State, "Volume written as a string dearer than as a number", Price.volumeText > Price.volume)
	-- (writes of the values they hold change nothing a script sees)
	local Changed = {}
	local Connection = S.Changed:Connect(function(Name)
		table.insert(Changed, Name)
	end)
	S.TimePosition = 0.3
	task.wait()
	table.clear(Changed)
	S.TimePosition = S.TimePosition
	S.PlaybackSpeed = S.PlaybackSpeed
	task.wait()
	print(State, "written the values they hold, Changed", #Changed, table.concat(Changed, ","), "TimePosition", P.num(S.TimePosition))
	Connection:Disconnect()
end
S:Play()
task.wait()
Report("playing")
S:Pause()
task.wait()
Report("paused")
S:Play()
S:Stop()
task.wait()
Report("stopped")
