-- Camera as Roblox's reference states it (expected/docs_camera.txt names the page): a new camera's documented defaults
-- (FieldOfView 70, HeadLocked true, ProjectionType Perspective, ViewportSize (1, 1) for a camera that is not the current
-- one), FieldOfView's clamp to [1, 120], CameraSubject refusing nil, CFrame set through CFrame.lookAt as the page's
-- example does, Focus having no bearing on CFrame, the enum each enum property takes and the type of the others,
-- NearPlaneZ's range and ViewportSize's read-only tags, GetRenderCFrame equal to CFrame with HeadLocked off,
-- GetPartsObscuringTarget with and without an ignore list, the unit rays of ScreenPointToRay and ViewportPointToRay,
-- WorldToViewportPoint's [0, 1] range for a camera that gets no viewport updates, WorldToScreenPoint and
-- WorldToViewportPoint on the current camera, and ZoomToExtents leaving every corner of the box in view
-- members: Camera.FieldOfView, Camera.HeadLocked, Camera.ProjectionType, Camera.ViewportSize, Camera.CameraSubject
-- members: Camera.CFrame, Camera.Focus
-- members: Camera.NearPlaneZ, Camera:GetRenderCFrame
-- members: Camera:GetPartsObscuringTarget, Camera:ScreenPointToRay, Camera:ViewportPointToRay, Camera:WorldToScreenPoint
-- members: Camera:WorldToViewportPoint, Camera:ZoomToExtents
-- not counted (only type, existence, no-error or a read-back): Camera.CameraType, Camera.FieldOfViewMode, Camera.OrthographicMode, Camera.DiagonalFieldOfView, Camera.MaxAxisFieldOfView, Camera.HeadScale, Camera.OrthographicSize, Camera.ViewStretch, Camera.VRTiltAndRollEnabled
local function F(X)
	if math.abs(X) < 5e-6 then
		X = 0
	end
	return string.format("%.5f", X)
end
local function V(Vector)
	return F(Vector.X) .. " " .. F(Vector.Y) .. " " .. F(Vector.Z)
end
local function Fails(Function)
	return tostring(not pcall(Function))
end

local Camera = Instance.new("Camera")
print("classname " .. Camera.ClassName)
print("isa-pvinstance " .. tostring(Camera:IsA("PVInstance")))
-- FieldOfView: "clamped between 1 and 120 degrees and defaults at 70"
print("field-of-view-default " .. P.num(Camera.FieldOfView))
for _, Value in { 50, 0, -5, 200, 120, 1 } do
	Camera.FieldOfView = Value
	print("field-of-view " .. P.num(Value) .. " " .. P.num(Camera.FieldOfView))
end
-- HeadLocked: "When true (default)"; ProjectionType: "Perspective (default)"
print("head-locked-default " .. tostring(Camera.HeadLocked))
print("projection-type-default " .. Camera.ProjectionType.Name)
Camera.ProjectionType = Enum.ProjectionType.Orthographic
print("projection-type-set " .. Camera.ProjectionType.Name)
-- cameras other than CurrentCamera "have an initial viewport size of (1, 1)"; ViewportSize is tagged ReadOnly
print("viewport-size-type " .. typeof(Camera.ViewportSize))
print("viewport-size-initial " .. P.nums(Camera.ViewportSize.X, Camera.ViewportSize.Y))
print("viewport-size-write-fails " .. Fails(function()
	Camera.ViewportSize = Vector2.new(10, 10)
end))
-- NearPlaneZ: "currently always between -0.1 and -0.5"; tagged ReadOnly
local Near = Camera.NearPlaneZ
print("near-plane-z-in-range " .. tostring(Near <= -0.1 + 1e-6 and Near >= -0.5 - 1e-6))
print("near-plane-z-write-fails " .. Fails(function()
	Camera.NearPlaneZ = -1
end))
-- the documented types
print("camera-type " .. tostring(Camera.CameraType.EnumType == Enum.CameraType))
print("field-of-view-mode " .. tostring(Camera.FieldOfViewMode.EnumType == Enum.FieldOfViewMode))
print("orthographic-mode " .. tostring(Camera.OrthographicMode.EnumType == Enum.OrthographicMode))
print("diagonal-field-of-view " .. typeof(Camera.DiagonalFieldOfView))
print("max-axis-field-of-view " .. typeof(Camera.MaxAxisFieldOfView))
print("head-scale " .. typeof(Camera.HeadScale))
print("orthographic-size " .. typeof(Camera.OrthographicSize))
print("view-stretch " .. typeof(Camera.ViewStretch))
print("vr-tilt-and-roll-enabled " .. typeof(Camera.VRTiltAndRollEnabled))
Camera.CameraType = Enum.CameraType.Scriptable
print("camera-type-set " .. Camera.CameraType.Name)
Camera.OrthographicSize = 20
print("orthographic-size-set " .. P.num(Camera.OrthographicSize))
Camera.HeadScale = 0.5
print("head-scale-set " .. P.num(Camera.HeadScale))
Camera.ProjectionType = Enum.ProjectionType.Perspective
Camera.FieldOfView = 70

-- CameraSubject: "cannot be set to nil. Attempting to do so will revert it to its previous value."
local Subject = Instance.new("Part")
Camera.CameraSubject = Subject
print("camera-subject-set " .. tostring(Camera.CameraSubject == Subject))
pcall(function()
	Camera.CameraSubject = nil
end)
P.sync()
print("camera-subject-nil-reverts " .. tostring(Camera.CameraSubject == Subject))

-- the page's example: positioned at (0, 10, 0), looking towards (10, 0, 0)
Camera.CFrame = CFrame.lookAt(Vector3.new(0, 10, 0), Vector3.new(10, 0, 0))
print("cframe-position " .. V(Camera.CFrame.Position))
print("cframe-look " .. V(Camera.CFrame.LookVector))
-- "Focus has no bearing on the position or orientation of the camera"
Camera.Focus = CFrame.new(50, 60, 70)
print("focus " .. V(Camera.Focus.Position))
print("focus-leaves-cframe " .. V(Camera.CFrame.Position))
-- "The camera's render CFrame will only be changed to account for the head when the HeadLocked property is true."
Camera.HeadLocked = false
local Render = Camera:GetRenderCFrame()
print("render-cframe-type " .. typeof(Render))
print("render-cframe " .. V(Render.Position) .. " / " .. V(Render.LookVector))

-- a camera that gets no viewport updates: WorldToViewportPoint's X and Y "will be in the range [0, 1] rather than in pixels"
Camera.CFrame = CFrame.new()
local Ahead, AheadOn = Camera:WorldToViewportPoint(Vector3.new(0, 0, -10))
print("viewport-point-ahead " .. F(Ahead.X) .. " " .. F(Ahead.Y) .. " " .. tostring(AheadOn))
local _, BehindOn = Camera:WorldToViewportPoint(Vector3.new(0, 0, 10))
print("viewport-point-behind-on-screen " .. tostring(BehindOn))
-- ZoomToExtents: "a specified bounding box is fully visible within the camera's viewport, without cropping any part of it"
local Box = CFrame.new(30, 5, -40) * CFrame.Angles(0, 0.5, 0)
local BoxSize = Vector3.new(8, 4, 6)
Camera:ZoomToExtents(Box, BoxSize)
local Visible = 0
for _, SX in { -1, 1 } do
	for _, SY in { -1, 1 } do
		for _, SZ in { -1, 1 } do
			local Point, OnScreen = Camera:WorldToViewportPoint(Box * (BoxSize / 2 * Vector3.new(SX, SY, SZ)))
			local Margin = 1e-4
			if OnScreen and Point.Z > 0 and Point.X >= -Margin and Point.X <= 1 + Margin and Point.Y >= -Margin and Point.Y <= 1 + Margin then
				Visible += 1
			end
		end
	end
end
print("zoom-to-extents-corners-visible " .. Visible)

-- GetPartsObscuringTarget: the parts between the camera's CFrame and each cast point, minus the ignore list
local Folder = Instance.new("Folder")
local Holder = Instance.new("Camera")
Holder.CFrame = CFrame.new(0, 500, 0)
Holder.Parent = Folder
local Wall = Instance.new("Part")
Wall.Anchored = true
Wall.Size = Vector3.new(4, 4, 1)
Wall.CFrame = CFrame.new(0, 500, -10)
Wall.Parent = Folder
Folder.Parent = workspace
local Obscuring = Holder:GetPartsObscuringTarget({ Vector3.new(0, 500, -20) }, {})
print("obscuring " .. #Obscuring .. " " .. tostring(Obscuring[1] == Wall))
print("obscuring-ignored " .. #Holder:GetPartsObscuringTarget({ Vector3.new(0, 500, -20) }, { Wall }))
print("obscuring-ignored-ancestor " .. #Holder:GetPartsObscuringTarget({ Vector3.new(0, 500, -20) }, { Folder }))
print("obscuring-in-front " .. #Holder:GetPartsObscuringTarget({ Vector3.new(0, 500, -5) }, {}))
Folder:Destroy()

-- the current camera: unit rays ("it is only one stud long"); a point straight ahead of it is within the bounds of the
-- screen, a point behind it is not
local Current = workspace.CurrentCamera
local Size = Current.ViewportSize
local ScreenRay = Current:ScreenPointToRay(Size.X / 2, Size.Y / 2)
print("screen-ray-type " .. typeof(ScreenRay))
print("screen-ray-unit " .. F(ScreenRay.Direction.Magnitude))
print("screen-ray-deep-unit " .. F(Current:ScreenPointToRay(Size.X / 4, Size.Y / 4, 10).Direction.Magnitude))
local ViewportRay = Current:ViewportPointToRay(Size.X / 2, Size.Y / 2, 0)
print("viewport-ray-type " .. typeof(ViewportRay))
print("viewport-ray-unit " .. F(ViewportRay.Direction.Magnitude))
print("viewport-ray-deep-unit " .. F(Current:ViewportPointToRay(Size.X / 4, Size.Y / 4, 10).Direction.Magnitude))
local Frame = Current.CFrame
local Point = Frame.Position + Frame.LookVector * 20
local InViewport, InViewportOn = Current:WorldToViewportPoint(Point)
print("current-viewport-ahead " .. typeof(InViewport) .. " " .. tostring(InViewportOn))
local InScreen, InScreenOn = Current:WorldToScreenPoint(Point)
print("current-screen-ahead " .. typeof(InScreen) .. " " .. tostring(InScreenOn))
local _, BehindViewport = Current:WorldToViewportPoint(Frame.Position - Frame.LookVector * 20)
local _, BehindScreen = Current:WorldToScreenPoint(Frame.Position - Frame.LookVector * 20)
print("current-behind-on-screen " .. tostring(BehindViewport) .. " " .. tostring(BehindScreen))
