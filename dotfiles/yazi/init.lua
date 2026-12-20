-- =========================================================
-- 🦅 Yazi Lua Initialization & UI Polish
-- =========================================================

-- 1. Git status signs in file list
require("git"):setup {
	order = 1500,
}

-- 2. Compact size + short modified date linemode
function Linemode:size_and_mtime()
	local time = math.floor(self._file.cha.mtime or 0)
	local date = ""
	if time > 0 then
		if os.date("%Y", time) == os.date("%Y") then
			date = os.date("%d %b", time)
		else
			date = os.date("%b '%y", time)
		end
	end

	local size = self._file:size()
	local size_str = ""
	if size then
		size_str = ya.readable_size(size)
	else
		local folder = cx.active:history(self._file.url)
		if folder then
			size_str = tostring(#folder.files) .. "i"
		end
	end

	if size_str ~= "" and date ~= "" then
		return string.format("%s  %s", size_str, date)
	elseif size_str ~= "" then
		return size_str
	end
	return date
end

-- 3. Subtle Arch/user badge on the left of the header bar
Header:children_add(function()
	if ya.target_family() ~= "unix" then
		return ""
	end
	local user = os.getenv("USER") or "user"
	return ui.Line {
		ui.Span(" 󰣇 " .. user .. " "):fg("#0e0f14"):bg("#c084fc"):bold(),
		ui.Span(" "):fg("#c084fc"),
	}
end, 500, Header.LEFT)

-- 4. Show symlink target in the status bar after the hovered filename
Status:children_add(function(self)
	local h = self._current.hovered
	if h and h.link_to then
		return ui.Span(" -> " .. tostring(h.link_to)):fg("#38bdf8"):italic()
	end
	return ""
end, 3300, Status.LEFT)
