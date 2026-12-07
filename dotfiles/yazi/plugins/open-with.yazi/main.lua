--- @since 26.8.15

local M = {}

local get_targets = ya.sync(function()
	local urls = {}
	for _, u in pairs(cx.active.selected) do
		urls[#urls + 1] = tostring(u.path or u)
	end
	if #urls == 0 then
		local h = cx.active.current.hovered
		if h then
			urls[1] = tostring(h.url.path or h.url)
		end
	end
	return urls
end)

function M:entry()
	local targets = get_targets()
	if #targets == 0 then
		return
	end

	local script = (os.getenv("HOME") or "") .. "/.config/yazi/plugins/open-with.yazi/open_with.py"
	local args = { script }
	for _, t in ipairs(targets) do
		args[#args + 1] = t
	end

	local permit = ui.hide()
	local status, err = Command("python3")
		:arg(args)
		:stdin(Command.INHERIT)
		:stdout(Command.INHERIT)
		:stderr(Command.INHERIT)
		:status()
	permit:drop()

	if not status then
		ya.notify { title = "Open With", content = tostring(err), timeout = 4, level = "error" }
	end
end

return M
