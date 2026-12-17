-- debug as Roblox's reference states it (expected/docs_debug.txt names the page): debug.info's options (s, l, n, a, f) at a
-- stack level and for a function, one value per option in the order given, level 0 being debug.info itself; traceback's
-- message as its first line, levels 0 and 1 alike, a higher level listing fewer frames, a thread's traceback; profilebegin
-- and profileend returning nothing; the memory category set, read back, returned as the previous one and reset; and
-- dumpcodesize raising an error outside the command bar
-- members: debug.traceback, debug.info, debug.getmemorycategory
-- members: debug.setmemorycategory, debug.resetmemorycategory, debug.dumpcodesize
-- not counted (only type, existence, no-error or a read-back): debug.profilebegin, debug.profileend
-- (each call goes through a table, so no optimization level inlines the function into its caller)
local Call = {}
local function Named()
	return debug.info(1, "n")
end
local function Arity2(A, B, ...) end
local function Arity1(A) end
local function Inner()
	return debug.info(2, "n")
end
local function Outer()
	local Name = Call.Inner()
	return Name
end
local function SelfReference()
	return debug.info(1, "f")
end
Call.Named, Call.Inner, Call.Outer, Call.SelfReference = Named, Inner, Outer, SelfReference

-- "n": the function's name; level 1 is the caller of debug.info, level 2 the function that called it
print("info-name " .. tostring(Call.Named()))
print("info-name-level2 " .. tostring(Call.Outer()))
print("info-name-function " .. tostring(debug.info(Arity1, "n")))
-- "l" at a level: the line of the call; for a function: the line it is defined on
print("info-line " .. P.num(debug.info(1, "l") - P.base))
print("info-line-function " .. P.num(debug.info(Named, "l") - P.base))
-- "a": the parameter count and whether the function is variadic
print("info-arity-variadic " .. table.concat({ tostring((debug.info(Arity2, "a"))), tostring(select(2, debug.info(Arity2, "a"))) }, " "))
print("info-arity-fixed " .. table.concat({ tostring((debug.info(Arity1, "a"))), tostring(select(2, debug.info(Arity1, "a"))) }, " "))
print("info-arity-none " .. table.concat({ tostring((debug.info(function() end, "a"))), tostring(select(2, debug.info(function() end, "a"))) }, " "))
-- "f": the function inspected; level 0 is debug.info itself
print("info-function " .. tostring(debug.info(Arity1, "f") == Arity1))
print("info-function-level1 " .. tostring(Call.SelfReference() == SelfReference))
print("info-level0-is-info " .. tostring(debug.info(0, "f") == debug.info))
-- "s": the source identifier, a string, the same for every function of this script
print("info-source-type " .. type(debug.info(1, "s")))
print("info-source-same " .. tostring(debug.info(Named, "s") == debug.info(1, "s")))
-- one value per option, in the order the options appear
local Line, Count, Variadic = debug.info(Arity2, "la")
print("info-order-la " .. P.num(Line - P.base) .. " " .. P.num(Count) .. " " .. tostring(Variadic))
local Count2, Variadic2, Line2, Function2 = debug.info(Arity2, "alf")
print("info-order-alf " .. P.num(Count2) .. " " .. tostring(Variadic2) .. " " .. P.num(Line2 - P.base) .. " " .. tostring(Function2 == Arity2))
print("info-count " .. P.num(select("#", debug.info(Arity2, "slnf"))))

-- traceback: a string whose first line is the message
local Trace = debug.traceback("hello")
print("traceback-type " .. type(Trace))
print("traceback-first-line " .. string.split(Trace, "\n")[1])
-- level 1 is the default, and 0 gives the same
local Default, One, Zero = debug.traceback("m"), debug.traceback("m", 1), debug.traceback("m", 0)
print("traceback-level-default-1 " .. tostring(Default == One) .. " level-0-1 " .. tostring(Zero == One))
-- a higher level starts further up, so it lists fewer frames
local function Levels()
	local A, B = debug.traceback("m", 1), debug.traceback("m", 2)
	return A, B
end
Call.Levels = Levels
local LevelOne, LevelTwo = Call.Levels()
print("traceback-level2-shorter " .. tostring(#LevelTwo < #LevelOne))
-- a thread's traceback, its message first
local Suspended = coroutine.create(function()
	local function Deep()
		coroutine.yield()
	end
	Deep()
end)
coroutine.resume(Suspended)
local ThreadTrace = debug.traceback(Suspended, "thread message")
print("traceback-thread-type " .. type(ThreadTrace))
print("traceback-thread-first-line " .. string.split(ThreadTrace, "\n")[1])
local TDefault, TOne, TZero = debug.traceback(Suspended, "t"), debug.traceback(Suspended, "t", 1), debug.traceback(Suspended, "t", 0)
print("traceback-thread-level-default-1 " .. tostring(TDefault == TOne) .. " level-0-1 " .. tostring(TZero == TOne))

-- profilebegin and profileend return no value
print("profilebegin-returns " .. P.num(select("#", debug.profilebegin("docs probe"))))
print("profileend-returns " .. P.num(select("#", debug.profileend())))

-- memory category: get returns a string; set returns the previous one and get then reads the new tag; reset returns
-- nothing and brings back the automatically assigned value
local Original = debug.getmemorycategory()
print("getmemorycategory-type " .. type(Original))
local Previous = debug.setmemorycategory("DocsProbeCategory")
print("setmemorycategory-returns-previous " .. tostring(Previous == Original))
print("getmemorycategory-after-set " .. debug.getmemorycategory())
print("setmemorycategory-again " .. debug.setmemorycategory("DocsProbeOther"))
print("resetmemorycategory-returns " .. P.num(select("#", debug.resetmemorycategory())))
print("resetmemorycategory-restores " .. tostring(debug.getmemorycategory() == Original))

-- dumpcodesize: only in Studio's command bar, an error anywhere else
print("dumpcodesize-raises " .. tostring(not pcall(debug.dumpcodesize)))
