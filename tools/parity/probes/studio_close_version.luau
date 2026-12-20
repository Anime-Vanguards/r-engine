-- _VERSION, "a string containing the current interpreter version" (the reference): its text in a game script, and that a script may
-- not write the global's table entry away for every script (its own environment only). Studio records the text.
-- members: _VERSION
print("version " .. P.try(function()
	return type(_VERSION), _VERSION
end))
print("version again " .. P.try(function()
	return _VERSION == _VERSION, #_VERSION
end))
