import { useState, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { Volume2, VolumeX } from 'lucide-react'; // Tambahkan VolumeX
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Slider } from '@/components/ui/slider';

interface AudioApp {
  pid: number;
  name: string;
  volume: number;
  icon: string | null;
}

export default function App() {
  const [sessions, setSessions] = useState<AudioApp[]>([]);
  // Simpan volume sebelumnya untuk fitur unmute
  const [prevVolumes, setPrevVolumes] = useState<{ [pid: number]: number }>({});

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    // Mendengarkan event "audio-update" yang dikirim secara kontinu dari backend Rust
    async function setupListener() {
      unlisten = await listen<AudioApp[]>('audio-update', (event) => {
        setSessions(event.payload);
      });
    }

    setupListener();

    // Cleanup listener saat komponen ditutup untuk mencegah memory leak
    return () => {
      if (unlisten) {
        unlisten();
      }
    };
  }, []);

  const handleSliderChange = async (pid: number, newVolume: number) => {
    setSessions(prevSessions =>
      prevSessions.map(s => (s.pid === pid ? { ...s, volume: newVolume } : s))
    );
    await invoke('change_volume', { pid, volume: newVolume });
  };

  // --- FUNGSI UNTUK MUTE / UNMUTE KETIK KLIK IKON ---
  const handleToggleMute = async (app: AudioApp) => {
    let newVolume = 0;

    if (app.volume > 0) {
      // Jika sedang menyala, simpan volume saat ini lalu set ke 0 (mute)
      setPrevVolumes(prev => ({ ...prev, [app.pid]: app.volume }));
      newVolume = 0;
    } else {
      // Jika sudah 0 (mute), kembalikan ke volume sebelumnya (default ke 0.5 jika tidak ada)
      newVolume = prevVolumes[app.pid] || 0.5;
    }

    // Update state lokal seketika agar UI responsif
    setSessions(prevSessions =>
      prevSessions.map(s => (s.pid === app.pid ? { ...s, volume: newVolume } : s))
    );

    // Kirim perintah ke backend Rust
    await invoke('change_volume', { pid: app.pid, volume: newVolume });
  };

  return (
    <div className="min-h-screen bg-zinc-950 text-zinc-50 p-6 font-sans">
      <div className="flex justify-between items-center mb-6">
        <h2 className="text-2xl font-bold tracking-tight">Windows Volume Mixer</h2>
      </div>

      {sessions.length === 0 ? (
        <p className="text-zinc-500 text-center py-10">Tidak ada aplikasi yang memutar audio saat ini.</p>
      ) : (
        <div className="grid gap-4">
          {sessions.map((app) => (
            <Card key={app.pid} className="bg-zinc-900 border-zinc-800 text-zinc-100 shadow-md">
              <CardHeader className="flex flex-row items-center justify-between pb-2 space-y-0">
                <CardTitle className="text-base font-medium flex items-center gap-3 capitalize">

                  {/* --- IKON BISA DIKLIK UNTUK MUTE/UNMUTE --- */}
                  <div
                    onClick={() => handleToggleMute(app)}
                    className="cursor-pointer p-1 rounded hover:bg-zinc-800 space-x-2 transition-colors flex items-center justify-center"
                    title={app.volume > 0 ? "Klik untuk Mute" : "Klik untuk Unmute"}
                  >
                    {app.icon ? (
                      <>
                        {app.volume > 0 ? (
                          <Volume2 className="w-5 h-5 text-emerald-400" />
                        ) : (
                          <VolumeX className="w-5 h-5 text-red-400" />
                        )}
                        <img
                          src={`data:image/png;base64,${app.icon}`}
                          alt={app.name}
                          className={`w-6 h-6 object-contain ${app.volume === 0 ? 'opacity-40 grayscale' : 'opacity-100'}`}
                        />
                      </>
                    ) : (
                      app.volume > 0 ? (
                        <Volume2 className="w-5 h-5 text-emerald-400" />
                      ) : (
                        <VolumeX className="w-5 h-5 text-red-400" />
                      )
                    )}
                  </div>

                  {app.name}
                </CardTitle>
                <span className="text-sm font-semibold text-zinc-400">
                  {Math.round(app.volume * 100)}%
                </span>
              </CardHeader>
              <CardContent>
                <Slider
                  defaultValue={[app.volume]}
                  value={[app.volume]}
                  max={1}
                  step={0.01}
                  onValueChange={(vals) => handleSliderChange(app.pid, vals as number)}
                  className="py-2 cursor-pointer"
                />
              </CardContent>
            </Card>
          ))}
        </div>
      )}
    </div>
  );
}