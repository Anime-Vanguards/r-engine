// This file is part of the Luau programming language and is licensed under MIT License; see LICENSE.txt for details
#pragma once

#include <math.h>

namespace Luau
{

// ARM produces a positive NaN for invalid arithmetic. Only set the sign on a newly generated NaN:
// negating a NaN and unpacking one from a string both supply an observable sign and payload.
inline double scalarResult(double result, double a, double b = 0)
{
#if !defined(__x86_64__) && (!defined(_M_X64) || defined(_M_ARM64EC))
    if (result != result && a == a && b == b)
        return -fabs(result);
#endif
    return result;
}

inline double scalarSqrt(double a)
{
    return scalarResult(sqrt(a), a);
}

inline double scalarPow(double a, double b)
{
    return scalarResult(pow(a, b), a, b);
}

} // namespace Luau
