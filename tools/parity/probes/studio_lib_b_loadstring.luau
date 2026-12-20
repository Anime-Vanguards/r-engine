-- loadstring on a client: what it returns for "return 1" (the Studio harness runs no loadstring, so this waits for a
-- recording)
-- members: loadstring
-- loadstring on a client
print("loadstring " .. P.try(function()
	local Function, Message = loadstring("return 1")
	return type(Function), type(Message)
end))
