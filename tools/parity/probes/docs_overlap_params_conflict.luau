-- What Roblox's reference states of Tolerance written outside its range (expected/docs_overlap_params_conflict.txt
-- names the page), kept apart from docs_overlap_params.luau: an older measurement kept by r-engine's tests disagrees,
-- so r-engine stays as it is until Studio is recorded.
-- members: OverlapParams.Tolerance
local Params = OverlapParams.new()
local function SetTolerance(Value)
	local Ok = pcall(function()
		Params.Tolerance = Value
	end)
	return if Ok then string.format("%.5f", Params.Tolerance) else "error"
end
print("tolerance-clamp-high " .. SetTolerance(1))
print("tolerance-clamp-low " .. SetTolerance(-1))
