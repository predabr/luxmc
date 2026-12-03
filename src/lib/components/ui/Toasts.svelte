<script lang="ts">
	export function push(
		_message: string,
		_level: "info" | "success" | "warning" | "error" = "info",
		_action?: { label: string; run: () => void }
	) {}
</script>
