# The tracker list

`trackers.txt` has the host names that Queen Browser blocks when they are asked for by the page of
another site. You can still open these sites yourself.

- **Source.** [EasyList and EasyPrivacy](https://easylist.to), made by their authors and many
  volunteers. Thank you! If a site breaks or a tracker gets through, look there first.
- **License.** The list is not under the license of the rest of this project. Like its sources, you
  may use it under the [GNU GPL 3](https://www.gnu.org/licenses/gpl-3.0.html) or later, or under
  [Creative Commons BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) or later. See
  [their license page](https://easylist.to/pages/licence.html).
- **What we changed.** We keep only the names from rules for a whole host, like
  `||tracker.example^`. We leave out rules for single paths, rules that hide parts of a page, and
  the exceptions.
- **In the app** it is a separate file, `Contents/Resources/trackers.lzfse`. You can unpack it with
  `compression_tool -decode -a lzfse -i trackers.lzfse -o trackers.txt`.

Run `lists/update.sh` to make it again from the newest lists. Then look at the difference before you
commit it.
