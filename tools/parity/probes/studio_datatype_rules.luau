-- Datatype rules Studio 0.751 follows otherwise than the reference pages state, with enough cases to tell the rule, for a
-- recording: which values Faces.new and Axes.new refuse (docs_faces.luau: a call with a boolean and an Enum.Axis item raises
-- "Faces.new expects Enum.NormalId inputs", one with a string and a number does not), how far apart FuzzyEq lets two vectors be
-- (docs_vector2.luau: (1, 2) and (1, 2.125) are equal within 0.0625), and how fromUniversalTime carries a negative field
-- (docs_date_time.luau: 2020-01-01 00:01:-10 reads 2019-12-31 23:58:50). Each line is the call's outcome.
-- members: Faces.new, Axes.new, Vector2:FuzzyEq, Vector3:FuzzyEq, DateTime.fromUniversalTime
local function Faced(Value)
	return `{Value.Top} {Value.Bottom} {Value.Left} {Value.Right} {Value.Back} {Value.Front}`
end
local function Axed(Value)
	return `{Value.X} {Value.Y} {Value.Z}`
end
local Odd = {
	{ "true", true },
	{ "false", false },
	{ "axis-item", Enum.Axis.Y },
	{ "material-item", Enum.Material.Plastic },
	{ "normal-item", Enum.NormalId.Top },
	{ "string", "Top" },
	{ "number", 3 },
	{ "table", {} },
	{ "vector", Vector3.zero },
	{ "function", print },
}
for _, Case in Odd do
	print("faces " .. Case[1] .. " " .. P.try(function()
		return Faced(Faces.new(Enum.NormalId.Right, Case[2]))
	end))
	print("axes " .. Case[1] .. " " .. P.try(function()
		return Axed(Axes.new(Enum.Axis.X, Case[2]))
	end))
end
print("faces nil-between " .. P.try(function()
	return Faced(Faces.new(Enum.NormalId.Right, nil, Enum.NormalId.Top))
end))

local Pairs = {
	{ { 1, 2 }, { 1, 2.125 }, 0.0625 },
	{ { 1, 2 }, { 1, 2.15 }, 0.0625 },
	{ { 1, 2 }, { 1, 2.2 }, 0.0625 },
	{ { 1, 2 }, { 1.125, 2 }, 0.0625 },
	{ { 1, 2 }, { 1.15, 2.15 }, 0.0625 },
	{ { 0, 0 }, { 0.05, 0 }, 0.0625 },
	{ { 0, 0 }, { 0.07, 0 }, 0.0625 },
	{ { 0, 0 }, { 0.05, 0.05 }, 0.0625 },
	{ { 100, 0 }, { 100, 5 }, 0.0625 },
	{ { 100, 0 }, { 100, 7 }, 0.0625 },
	{ { 100, 0 }, { 105, 0 }, 0.0625 },
	{ { 100, 0 }, { 107, 0 }, 0.0625 },
	{ { 10, 10 }, { 10.5, 10.5 }, 0.05 },
	{ { 10, 10 }, { 10.8, 10.8 }, 0.05 },
	{ { 1000, 0 }, { 1000.005, 0 } },
	{ { 1000, 0 }, { 1000.02, 0 } },
	{ { 0, 0 }, { 0.000005, 0 } },
	{ { 0, 0 }, { 0.00002, 0 } },
}
for _, Case in Pairs do
	local A, B, Epsilon = Case[1], Case[2], Case[3]
	local Label = `({A[1]}, {A[2]}) ({B[1]}, {B[2]}) {Epsilon or "default"}`
	-- (no epsilon passed at all where the case has none)
	print("fuzzy2 " .. Label .. " " .. P.try(function()
		local Left, Right = Vector2.new(A[1], A[2]), Vector2.new(B[1], B[2])
		return if Epsilon then Left:FuzzyEq(Right, Epsilon) else Left:FuzzyEq(Right)
	end))
	print("fuzzy3 " .. Label .. " " .. P.try(function()
		local Left, Right = Vector3.new(A[1], A[2], 0), Vector3.new(B[1], B[2], 0)
		return if Epsilon then Left:FuzzyEq(Right, Epsilon) else Left:FuzzyEq(Right)
	end))
end

local Times = {
	{ 2020, 1, 1, 0, 1, -10 },
	{ 2020, 1, 1, 0, 0, -10 },
	{ 2020, 1, 1, 0, 2, -10 },
	{ 2020, 1, 1, 0, 5, -10 },
	{ 2020, 1, 1, 0, 5, -70 },
	{ 2020, 1, 1, 0, 1, -1 },
	{ 2020, 1, 1, 0, 1, -60 },
	{ 2020, 1, 1, 1, -1, 0 },
	{ 2020, 1, 1, 1, -1, 30 },
	{ 2020, 1, 1, 2, 0, -10 },
	{ 2020, 1, 1, -1, 0, 0 },
	{ 2020, 1, 2, 0, 0, -10 },
	{ 2020, 3, 1, 0, 0, -10 },
	{ 2020, 1, 1, 0, 0, 70 },
	{ 2020, 1, 1, 0, 61, 0 },
}
for _, Fields in Times do
	print("utc " .. table.concat(Fields, ",") .. " " .. P.try(function()
		local Time = DateTime.fromUniversalTime(table.unpack(Fields)):ToUniversalTime()
		return `{Time.Year} {Time.Month} {Time.Day} {Time.Hour} {Time.Minute} {Time.Second} {Time.Millisecond}`
	end))
end
