-- buffer's vector reads and writes as Roblox's reference states them (expected/docs_buffer_vector.txt names the page):
-- x3 writes X, Y and Z as three contiguous 32-bit floats and reads them back; x2 writes X and Y only (the bytes after
-- are left alone) and its read sets Z to 0; values are 32-bit floats; accesses past the end error
-- members: buffer.readvectorf32x2, buffer.readvectorf32x3, buffer.writevectorf32x2, buffer.writevectorf32x3
local function Errors(Function, ...)
	return tostring(not pcall(Function, ...))
end

-- vectors: x3 writes X, Y, Z as three floats; x2 writes X and Y only, and its read sets Z to 0
local Vectors = buffer.create(12)
buffer.writevectorf32x3(Vectors, 0, vector.create(1, 2.5, -3))
print("vector3-floats " .. P.nums(buffer.readf32(Vectors, 0), buffer.readf32(Vectors, 4), buffer.readf32(Vectors, 8)))
local Read3 = buffer.readvectorf32x3(Vectors, 0)
print("vector3-read " .. P.nums(Read3.X, Read3.Y, Read3.Z))
buffer.fill(Vectors, 0, 0xFF)
buffer.writevectorf32x2(Vectors, 0, vector.create(4, -0.5, 9))
print("vector2-floats " .. P.nums(buffer.readf32(Vectors, 0), buffer.readf32(Vectors, 4)) .. " untouched " .. P.num(buffer.readu32(Vectors, 8)))
buffer.writef32(Vectors, 8, 7)
local Read2 = buffer.readvectorf32x2(Vectors, 0)
print("vector2-read " .. P.nums(Read2.X, Read2.Y, Read2.Z))
buffer.writef32(Vectors, 0, 0.1)
print("vector-f32 " .. P.num(buffer.readvectorf32x2(Vectors, 0).X))
print("vector-bounds " .. Errors(buffer.readvectorf32x3, Vectors, 4) .. " " .. Errors(buffer.writevectorf32x2, Vectors, 8, vector.create(1, 2, 3)) .. " " .. Errors(buffer.readvectorf32x2, Vectors, 4))
