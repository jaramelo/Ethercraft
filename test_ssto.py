import math

def find_t_for_altitude(target_altitude, R, orbit_alt=250000):
    from_len = R + orbit_alt
    to_len = R
    s = (orbit_alt - target_altitude) / orbit_alt
    
    # Binary search for t
    lo, hi = 0.0, 1.0
    for _ in range(50):
        mid = (lo + hi) / 2
        s_mid = mid**2 * (3.0 - 2.0 * mid)
        if s_mid < s:
            lo = mid
        else:
            hi = mid
    
    altitude_result = from_len + (to_len - from_len) * (lo**2 * (3.0 - 2.0 * lo)) - R
    return lo, altitude_result

# Test for different planet radii
for R_km in [2000, 4000, 6000, 8000]:
    R = R_km * 1000
    t, alt = find_t_for_altitude(21292.7, R)
    print(f'Planet R={R_km}km: t={t:.3f}, alt={alt:.1f}')
print()
print('If the SSTO transfer stops at t=0.82-0.86, it would be at ~21km altitude')
print('Check if something prevents t from reaching 1.0')