-- HttpService's request methods called from a client, which no page pins: whether GetAsync, PostAsync and RequestAsync raise there,
-- with what text, and whether at once. Recorded in a Studio play test's client under the coordinator's ruling of 2026-12-19 (the one
-- probe the harness lets call them, from a client only); the URL is under .invalid, so nothing could be reached even if a request
-- went out. No server half: on a server it prints one line and calls nothing.
-- members: HttpService:GetAsync, HttpService:PostAsync, HttpService:RequestAsync
if game:GetService("RunService"):IsServer() then
	print("a client's calls")
	return
end
local HttpService = game:GetService("HttpService")
local Url = "https://docs-probe.invalid/"
local function Call(Label, Function)
	local Done, Result = false, nil
	task.spawn(function()
		Result = P.try(Function)
		Done = true
	end)
	print(Label .. " " .. (if Done then "at once" else "later"))
	while not Done do
		task.wait()
	end
	print(Label .. " " .. Result)
end
Call("get-async", function()
	return HttpService:GetAsync(Url)
end)
Call("post-async", function()
	return HttpService:PostAsync(Url, "{}")
end)
Call("request-async", function()
	return typeof(HttpService:RequestAsync({ Url = Url, Method = "GET" }))
end)
