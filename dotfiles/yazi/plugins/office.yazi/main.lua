--- @since 26.8.15

local M = {}

function M:peek(job)
	local start, cache = os.clock(), ya.file_cache(job)
	if not cache then
		return
	end

	local ok, err, bound = self:preload(job)
	if bound and bound > 0 then
		return ya.emit("peek", { bound - 1, only_if = job.file.url, upper_bound = true })
	elseif not ok or err then
		return ya.preview_widget(job, err)
	end

	ya.sleep(math.max(0, rt.preview.image_delay / 1000 + start - os.clock()))

	local _, show_err = ya.image_show(cache, job.area)
	ya.preview_widget(job, show_err)
end

function M:seek(job)
	local h = cx.active.current.hovered
	if h and h.url == job.file.url then
		local step = ya.clamp(-1, job.units, 1)
		ya.emit("peek", { math.max(0, cx.active.preview.skip + step), only_if = job.file.url })
	end
end

function M:preload(job)
	local cache = ya.file_cache(job)
	if not cache or fs.cha(cache) then
		return true
	end

	local user = ya.user_name() or "user"
	local base_dir = "/tmp/yazi-office-" .. user
	local profile_dir = base_dir .. "/lo-profile"
	local lock_file = base_dir .. "/convert.lock"
	local cache_str = tostring(cache)
	local tmp_dir = base_dir .. "/" .. ya.hash(cache_str)
	local page = tostring((job.skip or 0) + 1)
	local src_path = tostring(job.file.path or job.file.url)
	local filter = 'pdf:draw_pdf_Export:{"PageRange":{"type":"string","value":"' .. page .. '"}}'

	fs.create("dir_all", Url(profile_dir))

	local script = [[
		set -e
		base="$1"
		lock="$2"
		profile="$3"
		tmpdir="$4"
		filter="$5"
		src="$6"
		cache="$7"
		quality="$8"

		exec 9>"$lock"
		flock 9

		if [ -f "$cache" ] || [ -f "${cache}.jpg" ]; then
			exit 0
		fi

		mkdir -p "$tmpdir"
		trap 'rm -rf "$tmpdir"' EXIT

		libreoffice --headless --norestore --nolockcheck \
			"-env:UserInstallation=file://$profile" \
			--convert-to "$filter" \
			--outdir "$tmpdir" \
			"$src" >/dev/null 2>&1

		pdf=$(find "$tmpdir" -maxdepth 1 -type f -iname '*.pdf' | head -n 1)
		if [ -z "$pdf" ]; then
			echo "Converted PDF not found" >&2
			exit 1
		fi

		pdftoppm -singlefile -jpeg -jpegopt "quality=$quality" -f 1 "$pdf" "$cache"
	]]

	local output, err = Command("sh")
		:arg({
			"-c",
			script,
			"yazi-office",
			base_dir,
			lock_file,
			profile_dir,
			tmp_dir,
			filter,
			src_path,
			cache_str,
			tostring(rt.preview.image_quality),
		})
		:stdin(Command.NULL)
		:stdout(Command.PIPED)
		:stderr(Command.PIPED)
		:output()

	if fs.cha(cache) then
		return true
	end

	if not output then
		return true, Err("Failed to run office previewer: %s", err)
	elseif not output.status.success then
		local pages = (job.skip or 0) > 0 and tonumber((output.stderr or ""):match("the last page %((%d+)%)"))
		return true, Err("Failed to preview `%s`: %s", job.file.name, output.stderr or ""), pages
	end

	local jpg = Url(cache_str .. ".jpg")
	if fs.cha(jpg) then
		return ya.image_precache(jpg, cache)
	end

	return true
end

return M
