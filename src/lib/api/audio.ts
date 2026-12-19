import { api } from "./client";

export interface AudioOutputDevice {
	deviceId: string;
	label: string;
	default: boolean;
}

export interface AudioOutputRoute {
	deviceId: string;
	routedInputs: number;
}

export function audioOutputDevices(): Promise<AudioOutputDevice[]> {
	return api.invoke<AudioOutputDevice[]>("audio_output_devices");
}

export function setAudioOutputDevice(deviceId: string): Promise<AudioOutputRoute> {
	return api.invoke<AudioOutputRoute>("audio_set_output_device", { deviceId });
}
